mod balances;
mod comprobantes;
mod comprobantes_import;
mod conciliacion;
mod consolidacion;
mod ctarea;
mod ctcost;
mod ctctl3;
mod ctelim01;
mod ctfoes;
mod ctlibr;
mod ctlogc01;
mod ctmovi02;
mod ctmovi25;
mod ctmovi40;
mod ctmovi60;
mod ctmovi60c;
mod ctmovi61;
mod ctmovi62;
mod ctmovi_postings;
mod ganancias_perdidas;
mod ple_additional;
mod tipo_cambio;

use crate::{acerca, contabilidad, export, movements, raw, sunat_consulta_cpe, vouchers};
use std::{
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Debug)]
struct UsageError(String);

impl std::fmt::Display for UsageError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(&self.0)
    }
}

impl std::error::Error for UsageError {}

fn usage_error(message: impl Into<String>) -> Box<dyn std::error::Error> {
    Box::new(UsageError(message.into()))
}

fn inventory(path: &Path, out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let mut files: Vec<_> = fs::read_dir(path)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()?;
    files.sort();
    writeln!(out, "table,records,field,type,width,decimals")?;
    for file in files
        .iter()
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dbf")))
    {
        let bytes = fs::read(file)?;
        let rows = raw::fields(&bytes).map_err(|e| format!("{}: {e}", file.display()))?;
        let name = file.file_name().unwrap().to_string_lossy();
        let count = u32::from_le_bytes(bytes[4..8].try_into()?);
        for (field, kind, width, decimals) in rows {
            writeln!(
                out,
                "{},{},{},{},{},{}",
                csv(&name),
                count,
                csv(&field),
                csv(&kind.to_string()),
                width,
                decimals
            )?;
        }
    }
    Ok(())
}

fn optional_path(args: &[std::ffi::OsString], index: usize) -> Option<&Path> {
    args.get(index)
        .filter(|path| path.as_os_str() != "-")
        .map(Path::new)
}

fn date_match_mode(args: &[std::ffi::OsString], index: usize) -> String {
    args.get(index)
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "2".to_owned())
}

fn yes_no(value: &std::ffi::OsStr, option: &str) -> Result<bool, Box<dyn std::error::Error>> {
    match value.to_str() {
        Some("S") => Ok(true),
        Some("N") => Ok(false),
        _ => Err(format!("{option} must be S or N").into()),
    }
}

fn is_bank_accounts_command(args: &[std::ffi::OsString]) -> bool {
    args.get(1)
        .is_some_and(|command| command == "cuentas-bancos" || command == "ctcheq07")
}

fn is_transfer_table_command(args: &[std::ffi::OsString]) -> bool {
    args.get(1)
        .is_some_and(|command| command == "transferencias" || command == "cttran01")
}

fn payment_program_context(
    args: &[std::ffi::OsString],
    marker: usize,
) -> contabilidad::comprobantes::PaymentProgramContext {
    contabilidad::comprobantes::PaymentProgramContext::new(
        Path::new(&args[marker + 1]),
        Path::new(&args[marker + 2]),
        &args[marker + 3].to_string_lossy(),
        &args[marker + 4].to_string_lossy(),
        &args[marker + 5].to_string_lossy(),
    )
}

fn is_payment_program_command(args: &[OsString]) -> bool {
    args.get(1)
        .is_some_and(|command| command == "tipo-pago-programa" || command == "cppagp01")
}

fn csv(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\"\""))
}

fn emitir_ctbala03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 18 | 19) {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 18 | 19)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(18) {
        None
    } else {
        optional_path(args, 18)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    let include_zero_rubrics = yes_no(&args[11], "include-zero-rubrics")?;
    let opening_only = yes_no(&args[12], "opening-only")?;
    let include_acm = yes_no(&args[13], "include-acm")?;
    let include_order_accounts = yes_no(&args[14], "include-order-accounts")?;
    let page_break_passive = yes_no(&args[16], "page-break-passive")?;
    contabilidad::ctbala03::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        include_zero_rubrics,
        opening_only,
        include_acm,
        include_order_accounts,
        &args[15].to_string_lossy(),
        page_break_passive,
        &args[17].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctvari06(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_some_and(|index| !matches!(index, 10 | 11)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    if references.is_none() && args.len() > 11 {
        return Err("reference catalogs require --references".into());
    }
    let centers = if references == Some(10) {
        None
    } else {
        optional_path(args, 10)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctvari06::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        contabilidad::ctvari06::Selection {
            month: &args[7].to_string_lossy(),
            subjournal: &args[8].to_string_lossy(),
            currency: &args[9].to_string_lossy(),
        },
        centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctbala04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let (format_table, include_zero, include_order, print_mode, page_break, language) =
        match args.get(8..) {
            Some([]) => (
                "10".into(),
                false,
                false,
                "dos-columnas".into(),
                false,
                "es".into(),
            ),
            Some([table, zero, order, mode, page, language]) => (
                table.to_string_lossy(),
                yes_no(zero, "include-zero-rubrics")?,
                yes_no(order, "include-order-accounts")?,
                mode.to_string_lossy(),
                yes_no(page, "page-break-passive")?,
                language.to_string_lossy(),
            ),
            _ => return Err(format!("usage: {CTBALA04_USAGE}").into()),
        };

    contabilidad::ctbala04::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &format_table,
        include_zero,
        include_order,
        &print_mode,
        page_break,
        &language,
        io::stdout().lock(),
    )
}

fn emitir_ctbala10(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 14 {
        return Err(format!("usage: {CTBALA10_USAGE}").into());
    }
    let decimals = yes_no(&args[10], "decimals")?;
    contabilidad::ctbala10::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        contabilidad::ctbala10::Selection {
            currency: &args[4].to_string_lossy(),
            account_start: &args[5].to_string_lossy(),
            account_end: &args[6].to_string_lossy(),
            month_start: &args[7].to_string_lossy(),
            month_end: &args[8].to_string_lossy(),
            break_digits: &args[9].to_string_lossy(),
            decimals,
            percentage_mode: &args[11].to_string_lossy(),
            spacing: &args[12].to_string_lossy(),
            title: &args[13].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctbala27(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !(13..=19).contains(&args.len()) {
        return Err(format!("usage: {}", contabilidad::ctbala27::USAGE).into());
    }
    let mut cursor = 13;
    let mut cost_center_index = None;
    let mut third_month_index = None;
    let mut references_index = None;
    while cursor < args.len() {
        match args[cursor].to_str() {
            Some("--third-period") => {
                if third_month_index.is_some() {
                    return Err("--third-period may be supplied only once".into());
                }
                if cursor + 1 >= args.len() {
                    return Err("--third-period needs a YYYY-MM value".into());
                }
                if args[cursor + 1]
                    .to_str()
                    .is_some_and(|value| value.starts_with("--"))
                {
                    return Err("--third-period needs a YYYY-MM value".into());
                }
                third_month_index = Some(cursor + 1);
                cursor += 2;
            }
            Some("--references") => {
                if references_index.is_some() {
                    return Err("--references may be supplied only once".into());
                }
                if cursor + 2 >= args.len() {
                    return Err("--references needs annex and document type CSV paths".into());
                }
                if args[cursor + 1..=cursor + 2]
                    .iter()
                    .any(|value| value.to_str().is_some_and(|path| path.starts_with("--")))
                {
                    return Err("--references needs annex and document type CSV paths".into());
                }
                references_index = Some(cursor);
                cursor += 3;
            }
            Some(value) if value.starts_with("--") => {
                return Err(format!("unknown CTBALA27 option {value}").into());
            }
            _ if cost_center_index.is_none() => {
                cost_center_index = Some(cursor);
                cursor += 1;
            }
            _ => return Err("unexpected CTBALA27 argument".into()),
        }
    }
    let cost_centers = cost_center_index.and_then(|index| optional_path(args, index));
    let annexes = references_index.and_then(|index| optional_path(args, index + 1));
    let document_types = references_index.and_then(|index| optional_path(args, index + 2));
    let third_month = third_month_index.map(|index| args[index].to_string_lossy());
    contabilidad::ctbala27::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        contabilidad::ctbala27::Selection {
            current_month: &args[8].to_string_lossy(),
            previous_month: &args[9].to_string_lossy(),
            third_month: third_month.as_deref(),
            currency: &args[10].to_string_lossy(),
            format_table: &args[11].to_string_lossy(),
            percentage_mode: &args[12].to_string_lossy(),
        },
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctgraf01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let cost_centers = optional_path(args, 20);
    let annexes = optional_path(args, 21);
    let document_types = optional_path(args, 22);
    contabilidad::ctgraf01::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        contabilidad::ctgraf01::Selection {
            start_month: &args[9].to_string_lossy(),
            end_month: &args[10].to_string_lossy(),
            currency: &args[11].to_string_lossy(),
            statement: &args[12].to_string_lossy(),
            selection_mode: &args[13].to_string_lossy(),
            period_mode: &args[14].to_string_lossy(),
            chart_type: &args[15].to_string_lossy(),
            title: &args[16].to_string_lossy(),
            x_title: &args[17].to_string_lossy(),
            y_title: &args[18].to_string_lossy(),
            scale: &args[19].to_string_lossy(),
        },
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctpres(
    args: &[std::ffi::OsString],
    command: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctpres30::{self, KeyInput};
    use std::io::Write;

    let usage = CTPRES30_USAGE.replace("ctpres30", command);
    let settings_index = args
        .iter()
        .position(|value| value == std::ffi::OsStr::new("--general-tables"));
    let (args, general_tables) = match settings_index {
        Some(index) if index + 2 == args.len() => {
            (&args[..index], Some(Path::new(&args[index + 1])))
        }
        Some(_) => return Err(usage.clone().into()),
        None => (args, None),
    };
    if args.len() < 3 {
        return Err(usage.clone().into());
    }
    let verb = args[2].to_string_lossy();
    let mut output = Vec::new();
    match (verb.as_ref(), args.len()) {
        ("inicializar", 3) => ctpres30::inicializar(&mut output)?,
        ("exportar", 4) => ctpres30::exportar(Path::new(&args[3]), &mut output)?,
        ("listar", 4..=8) => {
            let filter = |index: usize| {
                args.get(index)
                    .map(|value| value.to_string_lossy().into_owned())
                    .filter(|value| value != "-")
            };
            let period = filter(4);
            let basis = filter(5);
            let center = filter(6);
            let account = filter(7);
            ctpres30::listar(
                Path::new(&args[3]),
                period.as_deref(),
                basis.as_deref(),
                center.as_deref(),
                account.as_deref(),
                &mut output,
            )?
        }
        ("agregar" | "modificar", 13) => {
            let values = (6..=12)
                .map(|index| args[index].to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            let key = KeyInput {
                period: &values[0],
                currency: &values[1],
                basis: &values[2],
                cost_center: &values[3],
                statement: &values[4],
                account: &values[5],
            };
            if verb == "agregar" {
                ctpres30::agregar(
                    Path::new(&args[3]),
                    Path::new(&args[4]),
                    Path::new(&args[5]),
                    key,
                    &values[6],
                    &mut output,
                )?
            } else {
                ctpres30::modificar(
                    Path::new(&args[3]),
                    Path::new(&args[4]),
                    Path::new(&args[5]),
                    key,
                    &values[6],
                    &mut output,
                )?
            }
        }
        ("eliminar", 10) => {
            let values = (4..=8)
                .map(|index| args[index].to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            ctpres30::eliminar(
                Path::new(&args[3]),
                KeyInput {
                    period: &values[0],
                    currency: &values[1],
                    basis: &values[2],
                    cost_center: &values[3],
                    statement: &values[4],
                    account: &args[9].to_string_lossy(),
                },
                &mut output,
            )?
        }
        ("importar", 8) => ctpres30::importar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &mut output,
        )?,
        _ => return Err(usage.into()),
    }
    if let Some(general_tables) = general_tables {
        let currency = contabilidad::parametros_generales::moneda_presupuesto(general_tables)?;
        if verb != "inicializar" {
            ctpres30::validar_moneda(&std::fs::read(Path::new(&args[3]))?, &currency)?;
            ctpres30::validar_moneda(&output, &currency)?;
        }
    }
    io::stdout().lock().write_all(&output)?;
    Ok(())
}

fn emitir_ctpres11(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctpres11::run(&args[2..], io::stdout().lock())
}

fn emitir_ctfact(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctfact01;

    match (args[2].to_str(), args.len()) {
        (Some("crear"), 3) => ctfact01::crear(io::stdout().lock()),
        (Some("importar"), 4) => ctfact01::importar(Path::new(&args[3]), io::stdout().lock()),
        (Some("listar"), 4) => ctfact01::listar(Path::new(&args[3]), io::stdout().lock()),
        (Some("consultar"), 5) => ctfact01::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("agregar"), 5) => ctfact01::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        (Some("modificar"), 6) => ctfact01::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            Path::new(&args[5]),
            io::stdout().lock(),
        ),
        (Some("eliminar"), 5) => ctfact01::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(CTFACT_USAGE.into()),
    }
}

fn emitir_ctaju01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctaju01;

    match (args[2].to_str(), args.len()) {
        (Some("crear"), 3) => ctaju01::crear(io::stdout().lock()),
        (Some("importar"), 5) => ctaju01::importar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        (Some("listar"), 4) => ctaju01::listar(Path::new(&args[3]), io::stdout().lock()),
        (Some("consultar"), 6) => ctaju01::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("agregar"), 7) => ctaju01::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("modificar"), 9) => ctaju01::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            Path::new(&args[7]),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("eliminar"), 6) => ctaju01::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(CTAJU01_USAGE.into()),
    }
}

fn emitir_ctaju04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    match (args[2].to_str(), args.len()) {
        (Some("resumir"), 7) => contabilidad::ctaju04::resumir(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(CTAJU04_USAGE.into()),
    }
}

fn emitir_ctind01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctind01;

    match (args[2].to_str(), args.len()) {
        (Some("crear"), 3) => ctind01::crear(io::stdout().lock()),
        (Some("importar"), 4) => ctind01::importar(Path::new(&args[3]), io::stdout().lock()),
        (Some("listar"), 4) => ctind01::listar(Path::new(&args[3]), io::stdout().lock()),
        (Some("consultar"), 7) => ctind01::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("modificar"), 9) => ctind01::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("eliminar"), 7) => ctind01::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(CTIND01_USAGE.into()),
    }
}

fn emitir_ctpres13(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let rate_path = if args[5] == "-" {
        None
    } else {
        Some(Path::new(&args[5]))
    };
    contabilidad::ctpres13::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        rate_path,
        contabilidad::ctpres13::Selection {
            currency: &args[6].to_string_lossy(),
            month_start: &args[7].to_string_lossy(),
            month_end: &args[8].to_string_lossy(),
            rate_date: &args[9].to_string_lossy(),
            break_by_center: &args[10].to_string_lossy(),
            spacing: &args[11].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctpres15(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let centers = optional_path(args, 9);
    let annexes = optional_path(args, 10);
    let document_types = optional_path(args, 11);
    contabilidad::ctpres15::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        centers,
        annexes,
        document_types,
        contabilidad::ctpres15::Selection {
            currency: &args[12].to_string_lossy(),
            month: &args[13].to_string_lossy(),
            rate_date: &args[14].to_string_lossy(),
            statement: &args[15].to_string_lossy(),
            format_style: &args[16].to_string_lossy(),
            detail_accounts: &args[17].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctpres16(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let rates = optional_path(args, 5);
    contabilidad::ctpres16::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        rates,
        contabilidad::ctpres16::Selection {
            currency: &args[6].to_string_lossy(),
            month_limit: &args[7].to_string_lossy(),
            rate_date: &args[8].to_string_lossy(),
            budget_basis: &args[9].to_string_lossy(),
            report_mode: &args[10].to_string_lossy(),
            summary_digits: &args[11].to_string_lossy(),
            detail_digits: &args[12].to_string_lossy(),
            break_digits: &args[13].to_string_lossy(),
            account_start: &args[14].to_string_lossy(),
            account_end: &args[15].to_string_lossy(),
            positive_balances: &args[16].to_string_lossy(),
            title1: &args[17].to_string_lossy(),
            title2: &args[18].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_cpproa01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::cpproa01::{self, KeyInput, Selection};
    let text = |index: usize| args[index].to_string_lossy();
    match args[2].to_string_lossy().as_ref() {
        "inicializar" if args.len() == 3 => cpproa01::inicializar(io::stdout().lock()),
        "exportar" if args.len() == 5 => cpproa01::exportar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        "listar" if args.len() == 9 => cpproa01::listar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &text(5),
            &text(6),
            &text(7),
            &text(8),
            io::stdout().lock(),
        ),
        "consultar" if args.len() == 11 => cpproa01::consultar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            KeyInput {
                project_type: &text(5),
                project: &text(6),
                year: &text(7),
                month: &text(8),
                partida_type: &text(9),
                partida: &text(10),
            },
            io::stdout().lock(),
        ),
        "buscar" if args.len() == 6 => cpproa01::buscar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &text(5),
            io::stdout().lock(),
        ),
        "agregar" | "modificar" if args.len() == 13 => {
            let key = KeyInput {
                project_type: &text(5),
                project: &text(6),
                year: &text(7),
                month: &text(8),
                partida_type: &text(9),
                partida: &text(10),
            };
            if args[2] == "agregar" {
                cpproa01::agregar(
                    Path::new(&args[3]),
                    Path::new(&args[4]),
                    key,
                    &text(11),
                    &text(12),
                    io::stdout().lock(),
                )
            } else {
                cpproa01::modificar(
                    Path::new(&args[3]),
                    Path::new(&args[4]),
                    key,
                    &text(11),
                    &text(12),
                    io::stdout().lock(),
                )
            }
        }
        "eliminar" if args.len() == 11 => cpproa01::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            KeyInput {
                project_type: &text(5),
                project: &text(6),
                year: &text(7),
                month: &text(8),
                partida_type: &text(9),
                partida: &text(10),
            },
            io::stdout().lock(),
        ),
        "importar" if args.len() == 7 => cpproa01::importar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &text(6),
            io::stdout().lock(),
        ),
        "reporte" if args.len() == 8 => cpproa01::reporte(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Selection {
                project_type: &text(5),
                project_start: &text(6),
                project_end: &text(7),
            },
            io::stdout().lock(),
        ),
        _ => Err(CPPROA01_USAGE.into()),
    }
}

fn emitir_ctproa05(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    contabilidad::ctproa05::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        contabilidad::ctproa05::Selection {
            project_type: &text(9),
            project: &text(10),
            month: &text(11),
            cost_center_start: &text(12),
            cost_center_end: &text(13),
            currency: &text(14),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctpres12(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let centers = optional_path(args, 5);
    let rates = optional_path(args, 6);
    contabilidad::ctpres12::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        centers,
        rates,
        contabilidad::ctpres12::Selection {
            currency: &args[7].to_string_lossy(),
            month_limit: &args[8].to_string_lossy(),
            rate_date: &args[9].to_string_lossy(),
            account_digits: &args[10].to_string_lossy(),
            break_by_center: &args[11].to_string_lossy(),
            cost_center_start: &args[12].to_string_lossy(),
            cost_center_end: &args[13].to_string_lossy(),
            spacing: &args[14].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctpcdcb(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctpcdcb::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        optional_path(args, 6),
        Path::new(&args[7]),
        Path::new(&args[8]),
        contabilidad::ctpcdcb::Selection {
            currency: &args[9].to_string_lossy(),
            month_limit: &args[10].to_string_lossy(),
            rate_date: &args[11].to_string_lossy(),
            cost_center_start: &args[12].to_string_lossy(),
            cost_center_end: &args[13].to_string_lossy(),
            reference_annex_start: &args[14].to_string_lossy(),
            reference_annex_end: &args[15].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctpres17(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let centers = optional_path(args, 5);
    let rates = optional_path(args, 6);
    contabilidad::ctpres17::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        centers,
        rates,
        contabilidad::ctpres17::Selection {
            currency: &args[7].to_string_lossy(),
            month_limit: &args[8].to_string_lossy(),
            rate_date: &args[9].to_string_lossy(),
            account_digits: &args[10].to_string_lossy(),
            break_by_center: &args[11].to_string_lossy(),
            cost_center_start: &args[12].to_string_lossy(),
            cost_center_end: &args[13].to_string_lossy(),
            spacing: &args[14].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctpres40(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let mut selected_centers_path: Option<PathBuf> = None;
    let mut include_unclassified = false;
    let mut rubric_table: Option<String> = None;
    let mut general_tables_path: Option<PathBuf> = None;
    let mut index = 13;
    while index < args.len() {
        match args[index].as_os_str() {
            value if value == std::ffi::OsStr::new("--selected-centers") => {
                if selected_centers_path.is_some() || index + 1 >= args.len() {
                    return Err(
                        "--selected-centers requires one CSV path and may be used once".into(),
                    );
                }
                selected_centers_path = Some(PathBuf::from(&args[index + 1]));
                index += 2;
            }
            value if value == std::ffi::OsStr::new("--include-unclassified") => {
                if include_unclassified {
                    return Err("--include-unclassified may be used once".into());
                }
                include_unclassified = true;
                index += 1;
            }
            value if value == std::ffi::OsStr::new("--rubric-table") => {
                if rubric_table.is_some() || index + 2 >= args.len() {
                    return Err("--rubric-table requires 12|72 and a general-table CSV".into());
                }
                rubric_table = Some(args[index + 1].to_string_lossy().into_owned());
                general_tables_path = Some(PathBuf::from(&args[index + 2]));
                index += 3;
            }
            _ => {
                return Err(
                    format!("unknown CTPRES40 option {}", args[index].to_string_lossy()).into(),
                );
            }
        }
    }
    let currency = args[8].to_string_lossy();
    let month_limit = args[9].to_string_lossy();
    let rate_date = args[10].to_string_lossy();
    let cost_center_start = args[11].to_string_lossy();
    let cost_center_end = args[12].to_string_lossy();
    contabilidad::ctpres40::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        optional_path(args, 7),
        contabilidad::ctpres40::Selection {
            currency: &currency,
            month_limit: &month_limit,
            rate_date: &rate_date,
            cost_center_start: &cost_center_start,
            cost_center_end: &cost_center_end,
            selected_centers_path: selected_centers_path.as_deref(),
            include_unclassified,
            rubric_table: rubric_table.as_deref(),
            general_tables_path: general_tables_path.as_deref(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcost07(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() != 13 {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| index != 13) {
        return Err("--references must follow the cost-center range".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctcost07::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctmayo03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_some_and(|index| index != 8) {
        return Err("--references must follow the account range".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs cost-center and document type CSV paths".into());
    }
    let cost_centers = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctmayo03::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        cost_centers,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctmayo02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_some_and(|index| index != 10) {
        return Err("--references must follow the CTMAYO02 selection".into());
    }
    if references.is_none() && args.len() != 10 {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| args.len() != index + 4) {
        return Err("--references needs cost-center, annex, and document type CSV paths".into());
    }
    contabilidad::ctmayo02::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        optional_path(args, 4),
        references.and_then(|index| optional_path(args, index + 1)),
        references.and_then(|index| optional_path(args, index + 2)),
        references.and_then(|index| optional_path(args, index + 3)),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctmayo07(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 13 | 14) {
        return Err(CTMAYO07_USAGE.into());
    }
    if references.is_some_and(|index| !matches!(index, 13 | 14)) {
        return Err("--references must follow the CTMAYO07 selection".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = match references {
        Some(14) => Some(Path::new(&args[13])),
        Some(13) => None,
        None if args.len() == 14 => Some(Path::new(&args[13])),
        None => None,
        _ => unreachable!(),
    };
    contabilidad::ctmayo07::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        optional_path(args, 4),
        cost_centers,
        references.and_then(|index| optional_path(args, index + 1)),
        references.and_then(|index| optional_path(args, index + 2)),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctmayo08(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 13 | 14) {
        return Err(CTMAYO08_USAGE.into());
    }
    if references.is_some_and(|index| !matches!(index, 13 | 14)) {
        return Err("--references must follow the CTMAYO08 selection".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = match references {
        Some(14) => Some(Path::new(&args[13])),
        Some(13) => None,
        None if args.len() == 14 => Some(Path::new(&args[13])),
        None => None,
        _ => unreachable!(),
    };
    contabilidad::ctmayo08::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        optional_path(args, 4),
        cost_centers,
        references.and_then(|index| optional_path(args, index + 1)),
        references.and_then(|index| optional_path(args, index + 2)),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctmayo06(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 11 {
        return Err(CTMAYO06_USAGE.into());
    }
    contabilidad::ctmayo06::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        &args[4].to_string_lossy(),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctmayo44(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    match (
        args.get(2).and_then(|argument| argument.to_str()),
        args.len(),
    ) {
        (Some("disponibles"), 3) => contabilidad::ctmayo44::disponibles(io::stdout().lock()),
        (Some("plantilla"), 3) => contabilidad::ctmayo44::plantilla(io::stdout().lock()),
        (Some("listar"), 4) => {
            contabilidad::ctmayo44::listar(optional_path(args, 3), io::stdout().lock())
        }
        (Some("agregar"), 5) => contabilidad::ctmayo44::agregar(
            optional_path(args, 3),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("quitar"), 5) => contabilidad::ctmayo44::quitar(
            optional_path(args, 3),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("mover"), 6) => {
            let position = args[5]
                .to_string_lossy()
                .parse::<usize>()
                .map_err(|_| "position must be a positive integer")?;
            contabilidad::ctmayo44::mover(
                optional_path(args, 3),
                &args[4].to_string_lossy(),
                position,
                io::stdout().lock(),
            )
        }
        _ => Err(CTMAYO44_USAGE.into()),
    }
}

fn emitir_ctmayo43(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() < 10 {
        return Err(CTMAYO43_USAGE.into());
    }
    let mut fields = None;
    let mut cost_centers = None;
    let mut annexes = None;
    let mut document_types = None;
    let mut seen_fields = false;
    let mut seen_cost_centers = false;
    let mut seen_references = false;
    let mut index = 10;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--fields" if !seen_fields && index + 1 < args.len() => {
                fields = optional_path(args, index + 1);
                seen_fields = true;
                index += 2;
            }
            "--cost-centers" if !seen_cost_centers && index + 1 < args.len() => {
                cost_centers = optional_path(args, index + 1);
                seen_cost_centers = true;
                index += 2;
            }
            "--references" if !seen_references && index + 2 < args.len() => {
                annexes = optional_path(args, index + 1);
                document_types = optional_path(args, index + 2);
                seen_references = true;
                index += 3;
            }
            _ => return Err(CTMAYO43_USAGE.into()),
        }
    }
    let include_order_accounts = match args[9].to_str() {
        Some("S") => true,
        Some("N") => false,
        _ => return Err("include-order-accounts must be S or N".into()),
    };
    contabilidad::ctmayo43::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        optional_path(args, 4),
        cost_centers,
        annexes,
        document_types,
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        include_order_accounts,
        fields,
        io::stdout().lock(),
    )
}

fn emitir_ctmayo40(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let mut annexes = None;
    let mut document_types = None;
    let mut balances = None;
    let mut references_seen = false;
    let mut balances_seen = false;
    let mut index = 12;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--references" if !references_seen && index + 2 < args.len() => {
                annexes = optional_path(args, index + 1);
                document_types = optional_path(args, index + 2);
                references_seen = true;
                index += 3;
            }
            "--balances" if !balances_seen && index + 1 < args.len() => {
                if args[index + 1] == "-" {
                    return Err("--balances needs a CTBALH CSV path".into());
                }
                balances = Some(Path::new(&args[index + 1]));
                balances_seen = true;
                index += 2;
            }
            "--references" => {
                return Err(
                    "--references needs annex and document type CSV paths and may appear once"
                        .into(),
                );
            }
            "--balances" => {
                return Err("--balances needs a CTBALH CSV path and may appear once".into());
            }
            _ => {
                return Err(
                    format!("unknown CTMAYO40 option {}", args[index].to_string_lossy()).into(),
                );
            }
        }
    }
    contabilidad::ctmayo40::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        annexes,
        document_types,
        balances,
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctdocu30(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() < 12 {
        return Err("ctdocu30 needs journal, states, accounts, table catalog, annex catalog, dates, group, mode, and glosa".into());
    }
    let options = args[12..]
        .iter()
        .map(|value| value.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    contabilidad::ctdocu30::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        optional_path(args, 5),
        optional_path(args, 6),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &options,
        io::stdout().lock(),
    )
}

fn emitir_ctmayo04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_some_and(|index| !matches!(index, 11 | 12)) {
        return Err("--references must follow the CTMAYO04 selection".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(11) {
        None
    } else {
        optional_path(args, 11)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctmayo04::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctmayo05(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_some_and(|index| index != 11) {
        return Err("--references must follow the CTMAYO05 selection".into());
    }
    if references.is_some_and(|index| args.len() != index + 4) {
        return Err("--references needs cost-center, annex, and document type CSV paths".into());
    }
    contabilidad::ctmayo05::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        optional_path(args, 4),
        references.and_then(|index| optional_path(args, index + 1)),
        references.and_then(|index| optional_path(args, index + 2)),
        references.and_then(|index| optional_path(args, index + 3)),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctcost08(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_some_and(|index| index != 15) {
        return Err("--references must follow the center range and subtotal choice".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.map(|index| Path::new(&args[index + 1]));
    let document_types = references.map(|index| Path::new(&args[index + 2]));
    contabilidad::ctcost08::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        Path::new(&args[11]),
        &args[12].to_string_lossy(),
        &args[13].to_string_lossy(),
        &args[14].to_string_lossy(),
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctcost05(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() != 13 {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| index != 13) {
        return Err("--references must follow the sign-change option".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctcost05::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctdiar02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let states = args.get(11).and_then(|_| optional_path(args, 11));
    contabilidad::ctdiar02::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        states,
        contabilidad::ctdiar02::Selection {
            currency: &args[5].to_string_lossy(),
            subjournal_start: &args[6].to_string_lossy(),
            subjournal_end: &args[7].to_string_lossy(),
            glosa: &args[8].to_string_lossy(),
            voucher_totals: &args[9].to_string_lossy(),
            extended_name: &args[10].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdocu13(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 14 | 15) {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 14 | 15)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(14) {
        None
    } else {
        optional_path(args, 14)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctdocu13::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        &args[13].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_estado_cuenta_documento(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::estado_cuenta_documento::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        contabilidad::estado_cuenta_documento::Selection {
            document_type_start: &args[8].to_string_lossy(),
            document_number_start: &args[9].to_string_lossy(),
            document_type_end: &args[10].to_string_lossy(),
            document_number_end: &args[11].to_string_lossy(),
            account_start: &args[12].to_string_lossy(),
            account_end: &args[13].to_string_lossy(),
            annex_start: &args[14].to_string_lossy(),
            annex_end: &args[15].to_string_lossy(),
            date_start: &args[16].to_string_lossy(),
            date_end: &args[17].to_string_lossy(),
            glosa_mode: &args[18].to_string_lossy(),
            print_annex: &args[19].to_string_lossy(),
            print_document_totals: &args[20].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctanac03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctanac03::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        contabilidad::ctanac03::Selection {
            currency: None,
            annex_type: &args[7].to_string_lossy(),
            annex_start: &args[8].to_string_lossy(),
            annex_end: &args[9].to_string_lossy(),
            date_start: &args[10].to_string_lossy(),
            date_end: &args[11].to_string_lossy(),
            glosa_mode: &args[12].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_estado_cuenta_anexo(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctanac03::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        contabilidad::ctanac03::Selection {
            currency: Some(&args[7].to_string_lossy()),
            annex_type: &args[8].to_string_lossy(),
            annex_start: &args[9].to_string_lossy(),
            annex_end: &args[10].to_string_lossy(),
            date_start: &args[11].to_string_lossy(),
            date_end: &args[12].to_string_lossy(),
            glosa_mode: &args[13].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctanac02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctanac02::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        contabilidad::ctanac02::Selection {
            annex_type: &args[8].to_string_lossy(),
            annex: &args[9].to_string_lossy(),
            cost_title: &args[10].to_string_lossy(),
            cost_start: &args[11].to_string_lossy(),
            cost_end: &args[12].to_string_lossy(),
            account_start: &args[13].to_string_lossy(),
            account_end: &args[14].to_string_lossy(),
            date_start: &args[15].to_string_lossy(),
            date_end: &args[16].to_string_lossy(),
            glosa_mode: &args[17].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctanac04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctanac04::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::ctanac04::Selection {
            annex_type: &args[5].to_string_lossy(),
            annex_start: &args[6].to_string_lossy(),
            annex_end: &args[7].to_string_lossy(),
            account_start: &args[8].to_string_lossy(),
            account_end: &args[9].to_string_lossy(),
            currency: &args[10].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcomc01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let date_basis = args
        .get(5)
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "documento".to_owned());
    let order = args
        .get(6)
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "proveedor".to_owned());
    contabilidad::ctcomc01::emitir(
        Path::new(&args[3]),
        contabilidad::ctcomc01::Selection {
            month: &args[4].to_string_lossy(),
            date_basis: &date_basis,
            order: &order,
        },
        io::stdout().lock(),
    )
}

fn emitir_ctanac05(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctanac05::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        contabilidad::ctanac05::Selection {
            annex_type: &args[6].to_string_lossy(),
            annex_start: &args[7].to_string_lossy(),
            annex_end: &args[8].to_string_lossy(),
            date_start: &args[9].to_string_lossy(),
            date_end: &args[10].to_string_lossy(),
            glosa_mode: &args[11].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctanre01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctanre01::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        contabilidad::ctanre01::Selection {
            annex_type: &args[6].to_string_lossy(),
            annex_start: &args[7].to_string_lossy(),
            annex_end: &args[8].to_string_lossy(),
            date_start: &args[9].to_string_lossy(),
            date_end: &args[10].to_string_lossy(),
            account_start: &args[11].to_string_lossy(),
            account_end: &args[12].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctanre02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctanre02::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        contabilidad::ctanre02::Selection {
            annex_type: &args[7].to_string_lossy(),
            annex_start: &args[8].to_string_lossy(),
            annex_end: &args[9].to_string_lossy(),
            cost_center_start: &args[10].to_string_lossy(),
            cost_center_end: &args[11].to_string_lossy(),
            account_start: &args[12].to_string_lossy(),
            account_end: &args[13].to_string_lossy(),
            date_start: &args[14].to_string_lossy(),
            date_end: &args[15].to_string_lossy(),
            currency: &args[16].to_string_lossy(),
            mode: &args[17].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctanre03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctanre03::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        contabilidad::ctanre03::Selection {
            annex_type: &args[6].to_string_lossy(),
            annex_start: &args[7].to_string_lossy(),
            annex_end: &args[8].to_string_lossy(),
            date_start: &args[9].to_string_lossy(),
            date_end: &args[10].to_string_lossy(),
            account_start: &args[11].to_string_lossy(),
            account_end: &args[12].to_string_lossy(),
            glosa_mode: &args[13].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregc10(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 14 {
        return Err(CTREGC10_USAGE.into());
    }
    let text = |index: usize| args[index].to_string_lossy();
    contabilidad::ctregc10::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        contabilidad::ctregc10::Selection {
            project_start: &text(7),
            project_end: &text(8),
            cost_center_start: &text(9),
            cost_center_end: &text(10),
            month_start: &text(11),
            month_end: &text(12),
            language: &text(13),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctanac06(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctanac06::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        contabilidad::ctanac06::Selection {
            annex_start: &args[6].to_string_lossy(),
            annex_end: &args[7].to_string_lossy(),
            date_start: &args[8].to_string_lossy(),
            date_end: &args[9].to_string_lossy(),
            glosa_mode: &args[10].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdiar03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdiar03::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        contabilidad::ctdiar03::Selection {
            currency: &args[4].to_string_lossy(),
            digits: args[5].to_string_lossy().parse()?,
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdiar04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdiar04::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::ctdiar04::Selection {
            currency: &args[5].to_string_lossy(),
            subjournal_start: &args[6].to_string_lossy(),
            subjournal_end: &args[7].to_string_lossy(),
            digits: args[8].to_string_lossy().parse()?,
            print_date: &args[9].to_string_lossy(),
            report_date: &args[10].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdiar05(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 12 {
        return Err(CTDIAR05_USAGE.into());
    }
    contabilidad::ctdiar05::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctdiar06(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdiar06::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::ctdiar06::Selection {
            subjournal: &args[5].to_string_lossy(),
            range_type: &args[6].to_string_lossy(),
            range_start: &args[7].to_string_lossy(),
            range_end: &args[8].to_string_lossy(),
            level: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregb01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctregb01::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::ctregb01::Selection {
            month: &args[5].to_string_lossy(),
            account: &args[6].to_string_lossy(),
            currency: &args[7].to_string_lossy(),
            glosa_mode: &args[8].to_string_lossy(),
            print_date: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregb02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let cost_centers = if args[5] == "-" {
        None
    } else {
        Some(Path::new(&args[5]))
    };
    let annexes = if args[6] == "-" {
        None
    } else {
        Some(Path::new(&args[6]))
    };
    let document_types = if args[7] == "-" {
        None
    } else {
        Some(Path::new(&args[7]))
    };
    contabilidad::ctregb02::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        cost_centers,
        annexes,
        document_types,
        contabilidad::ctregb02::Selection {
            month: &args[8].to_string_lossy(),
            account_start: &args[9].to_string_lossy(),
            account_end: &args[10].to_string_lossy(),
            currency: &args[11].to_string_lossy(),
            glosa_mode: &args[12].to_string_lossy(),
            spacing: &args[13].to_string_lossy(),
            print_date: &args[14].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregb03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let cost_centers = optional_path(args, 5);
    let annexes = optional_path(args, 6);
    let document_types = optional_path(args, 7);
    contabilidad::ctregb03::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        cost_centers,
        annexes,
        document_types,
        contabilidad::ctregb03::Selection {
            month: &args[8].to_string_lossy(),
            account_start: &args[9].to_string_lossy(),
            account_end: &args[10].to_string_lossy(),
            currency: &args[11].to_string_lossy(),
            glosa_mode: &args[12].to_string_lossy(),
            contra_summary: &args[13].to_string_lossy(),
            print_date: &args[14].to_string_lossy(),
            extended_company: &args[15].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregb04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let cost_centers = optional_path(args, 5);
    let annexes = optional_path(args, 6);
    let document_types = optional_path(args, 7);
    contabilidad::ctregb04::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        cost_centers,
        annexes,
        document_types,
        contabilidad::ctregb04::Selection {
            month: &args[8].to_string_lossy(),
            account_start: &args[9].to_string_lossy(),
            account_end: &args[10].to_string_lossy(),
            currency: &args[11].to_string_lossy(),
            glosa_mode: &args[12].to_string_lossy(),
            spacing: &args[13].to_string_lossy(),
            print_date: &args[14].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn ejecutar_ctcuar06(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 5 || args[2] != "importar" {
        return Err("usage: contable ctcuar06 importar PLANILLA.DBF GENERAL_TABLES.csv".into());
    }
    contabilidad::ctcuar06::importar(
        Path::new(&args[3]),
        Path::new(&args[4]),
        io::stdout().lock(),
    )?;
    Ok(())
}

fn emitir_ctfluj01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctfluj01;

    let section = args
        .get(2)
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    let operation = args
        .get(3)
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    match (section, operation, args.len()) {
        ("actividades", "importar", 5) => {
            ctfluj01::importar_actividades(Path::new(&args[4]), io::stdout().lock())
        }
        ("rubros", "crear", 4) => ctfluj01::crear(io::stdout().lock()),
        ("rubros", "importar", 8) => ctfluj01::importar_rubros(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            io::stdout().lock(),
        ),
        ("rubros", "agregar", 10) => {
            let code = args[6].to_string_lossy();
            let name = args[7].to_string_lossy();
            let activity = args[8].to_string_lossy();
            let sign = args[9].to_string_lossy();
            ctfluj01::agregar(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &code,
                &name,
                &activity,
                &sign,
                io::stdout().lock(),
            )
        }
        ("rubros", "modificar", 10) => {
            let code = args[6].to_string_lossy();
            let name = args[7].to_string_lossy();
            let activity = args[8].to_string_lossy();
            let sign = args[9].to_string_lossy();
            ctfluj01::modificar(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &code,
                &name,
                &activity,
                &sign,
                io::stdout().lock(),
            )
        }
        ("rubros", "eliminar", 6) => {
            let code = args[5].to_string_lossy();
            ctfluj01::eliminar(Path::new(&args[4]), &code, io::stdout().lock())
        }
        ("rubros", "listar", 7 | 8) => {
            let order = args[6].to_string_lossy();
            let query = args
                .get(7)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default();
            ctfluj01::listar(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &order,
                &query,
                io::stdout().lock(),
            )
        }
        ("rubros", "consultar", 7) => {
            let code = args[6].to_string_lossy();
            ctfluj01::consultar(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &code,
                io::stdout().lock(),
            )
        }
        _ => Err("usage: contable ctfluj01 actividades importar TABLE_GENERAL.csv | rubros crear | rubros importar RUBRICS.csv RUBRIC_AREAS.csv ACTIVITIES.csv AREAS.csv | rubros agregar|modificar FLOW.csv ACTIVITIES.csv CODE NAME ACTIVITY SIGN | rubros eliminar FLOW.csv CODE | rubros listar FLOW.csv ACTIVITIES.csv codigo|descripcion [QUERY] | rubros consultar FLOW.csv ACTIVITIES.csv CODE".into()),
    }
}

fn emitir_ctfluj02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctfluj02;

    let section = args
        .get(2)
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    let operation = args
        .get(3)
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    match (section, operation, args.len()) {
        ("areas", "asignar", 8 | 9) => {
            let rubric = args[6].to_string_lossy();
            let area = args[7].to_string_lossy();
            let description = args.get(8).map(|value| value.to_string_lossy());
            ctfluj02::asignar(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &rubric,
                &area,
                description.as_deref(),
                io::stdout().lock(),
            )
        }
        ("areas", "modificar", 9) => {
            let rubric = args[6].to_string_lossy();
            let area = args[7].to_string_lossy();
            let description = args[8].to_string_lossy();
            ctfluj02::modificar(
                Path::new(&args[4]),
                Path::new(&args[5]),
                &rubric,
                &area,
                &description,
                io::stdout().lock(),
            )
        }
        ("areas", "eliminar", 7) => {
            let rubric = args[5].to_string_lossy();
            let area = args[6].to_string_lossy();
            ctfluj02::eliminar(
                Path::new(&args[4]),
                &rubric,
                &area,
                io::stdout().lock(),
            )
        }
        ("areas", "listar", 6) => {
            let rubric = args[5].to_string_lossy();
            ctfluj02::listar(Path::new(&args[4]), &rubric, io::stdout().lock())
        }
        _ => Err("usage: contable ctfluj02 areas asignar FLOW.csv AREAS.csv RUBRIC AREA [DESCRIPTION] | areas modificar FLOW.csv AREAS.csv RUBRIC AREA DESCRIPTION | areas eliminar FLOW.csv RUBRIC AREA | areas listar FLOW.csv RUBRIC".into()),
    }
}

fn emitir_ctfluj03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctfluj03::{self, Selection};

    if args.len() != 18 {
        return Err("usage: contable ctfluj03 STATES.csv JOURNAL.csv ACCOUNTS.csv COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- FLOW.csv ACTIVITIES.csv YYYY-MM MN|US conasev|318 acumulado|mes COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N) SHOW_CODES(S|N)".into());
    }
    let optional_path =
        |index: usize| (args[index] != "-").then(|| Path::new(args[index].as_os_str()));
    let company_extended = if args[15] == "-" {
        String::new()
    } else {
        args[15].to_string_lossy().into_owned()
    };
    let month = args[10].to_string_lossy();
    let currency = args[11].to_string_lossy();
    let format = args[12].to_string_lossy();
    let basis = args[13].to_string_lossy();
    let company = args[14].to_string_lossy();
    let use_extended_company = args[16].to_string_lossy();
    let show_codes = args[17].to_string_lossy();
    ctfluj03::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        optional_path(5),
        optional_path(6),
        optional_path(7),
        Path::new(&args[8]),
        Path::new(&args[9]),
        Selection {
            month: &month,
            currency: &currency,
            format: &format,
            basis: &basis,
            company: &company,
            company_extended: &company_extended,
            use_extended_company: &use_extended_company,
            show_codes: &show_codes,
        },
        io::stdout().lock(),
    )
}

fn emitir_ctpatn01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctpatn01;

    let operation = args
        .get(2)
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    match (operation, args.len()) {
        ("crear", 3) => ctpatn01::crear(io::stdout().lock()),
        ("importar", 5) => ctpatn01::importar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        ("agregar", 8) => {
            let code = args[5].to_string_lossy();
            let description = args[6].to_string_lossy();
            let account = args[7].to_string_lossy();
            ctpatn01::agregar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                &code,
                &description,
                &account,
                io::stdout().lock(),
            )
        }
        ("modificar", 9) => {
            let code = args[5].to_string_lossy();
            let old_account = args[6].to_string_lossy();
            let description = args[7].to_string_lossy();
            let new_account = args[8].to_string_lossy();
            ctpatn01::modificar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                &code,
                &old_account,
                &description,
                &new_account,
                io::stdout().lock(),
            )
        }
        ("eliminar", 6) => {
            let code = args[4].to_string_lossy();
            let account = args[5].to_string_lossy();
            ctpatn01::eliminar(
                Path::new(&args[3]),
                &code,
                &account,
                io::stdout().lock(),
            )
        }
        ("consultar", 5) => {
            let code = args[4].to_string_lossy();
            ctpatn01::consultar(Path::new(&args[3]), &code, io::stdout().lock())
        }
        ("listar", 4 | 5) => {
            let query = args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default();
            ctpatn01::listar(Path::new(&args[3]), &query, io::stdout().lock())
        }
        _ => Err("usage: contable ctpatn01 crear | importar LEGACY_ITEMS.csv ACCOUNTS.csv | agregar ITEMS.csv ACCOUNTS.csv CODE DESCRIPTION ACCOUNT | modificar ITEMS.csv ACCOUNTS.csv CODE OLD_ACCOUNT DESCRIPTION NEW_ACCOUNT | eliminar ITEMS.csv CODE ACCOUNT | consultar ITEMS.csv CODE | listar ITEMS.csv [QUERY]".into()),
    }
}

fn ejecutar_tipos_documento(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::tipos_documento;

    let operation = args
        .get(2)
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    match (operation, args.len()) {
        ("crear", 3) => tipos_documento::crear(io::stdout().lock()),
        ("importar", 4) => tipos_documento::importar(Path::new(&args[3]), io::stdout().lock()),
        ("agregar", 9) => {
            let table = args[5].to_string_lossy();
            let code = args[6].to_string_lossy();
            let name = args[7].to_string_lossy();
            let side = args[8].to_string_lossy();
            tipos_documento::agregar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                &table,
                &code,
                &name,
                &side,
                io::stdout().lock(),
            )
        }
        ("modificar", 10) => {
            let table = args[5].to_string_lossy();
            let old_code = args[6].to_string_lossy();
            let new_code = args[7].to_string_lossy();
            let name = args[8].to_string_lossy();
            let side = args[9].to_string_lossy();
            tipos_documento::modificar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                &table,
                &old_code,
                &new_code,
                &name,
                &side,
                io::stdout().lock(),
            )
        }
        ("eliminar", 6) => tipos_documento::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        ("consultar", 6) => tipos_documento::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        ("listar", 4..=6) => {
            let table = args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_else(|| "-".into());
            let query = args
                .get(5)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default();
            tipos_documento::listar(Path::new(&args[3]), &table, &query, io::stdout().lock())
        }
        _ => Err(TIPOS_DOCUMENTO_USAGE.into()),
    }
}

fn ejecutar_ctdocf01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctdocf01;

    let operation = args
        .get(2)
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    match (operation, args.len()) {
        ("crear", 3) => ctdocf01::crear(io::stdout().lock()),
        ("importar", 4) => ctdocf01::importar(Path::new(&args[3]), io::stdout().lock()),
        ("agregar", 9 | 11) => {
            let audit_user = match args.get(9..) {
                None | Some([]) => None,
                Some([flag, user]) if flag == "--audit-user" => {
                    Some(user.to_str().ok_or("audit user must be valid UTF-8")?)
                }
                _ => return Err(CTDOCF01_USAGE.into()),
            };
            ctdocf01::agregar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                &args[6].to_string_lossy(),
                &args[7].to_string_lossy(),
                &args[8].to_string_lossy(),
                audit_user,
                io::stdout().lock(),
            )
        }
        ("modificar", 9) => ctdocf01::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        ),
        ("eliminar", 5) => ctdocf01::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        ("consultar", 5) => ctdocf01::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        ("listar", 4 | 5) => ctdocf01::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        ),
        _ => Err(CTDOCF01_USAGE.into()),
    }
}

fn emitir_ctpatn03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctpatn03::{self, Selection};

    if args.len() != 16 {
        return Err("usage: contable ctpatn03 STATES.csv JOURNAL.csv ACCOUNTS.csv COST_CENTERS|- ANNEXES.csv DOC_TYPES|- EQUITY_ITEMS.csv GENERAL_TABLES.csv YYYY-MM MN|US conasev|3.19 COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)".into());
    }
    let month = args[10].to_string_lossy();
    let currency = args[11].to_string_lossy();
    let format = args[12].to_string_lossy();
    let company = args[13].to_string_lossy();
    let company_extended = args[14].to_string_lossy();
    let use_extended_company = args[15].to_string_lossy();
    ctpatn03::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        optional_path(args, 5),
        Path::new(&args[6]),
        optional_path(args, 7),
        Path::new(&args[8]),
        Path::new(&args[9]),
        Selection {
            month: &month,
            currency: &currency,
            format: &format,
            company: &company,
            company_extended: &company_extended,
            use_extended_company: &use_extended_company,
        },
        io::stdout().lock(),
    )
}

fn emitir_ctple11(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctple11::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        Path::new(&args[7]),
        io::stdout().lock(),
    )
}

fn emitir_ctple12(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctple12::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        Path::new(&args[6]),
        io::stdout().lock(),
    )
}

fn emitir_ctcpl510(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args[2].to_string_lossy().as_ref() {
        "crear" if args.len() == 3 => contabilidad::ctcpl510::crear(io::stdout().lock()),
        "listar" if matches!(args.len(), 4 | 5) => {
            let period = args.get(4).map(|value| value.to_string_lossy());
            contabilidad::ctcpl510::listar(
                Path::new(&args[3]),
                period.as_deref(),
                io::stdout().lock(),
            )
        }
        "buscar" if args.len() == 5 => {
            contabilidad::ctcpl510::buscar(Path::new(&args[3]), &text(4), io::stdout().lock())
        }
        "consultar" if args.len() == 9 => contabilidad::ctcpl510::consultar(
            Path::new(&args[3]),
            contabilidad::ctcpl510::Selection {
                declaration_period: &text(4),
                voucher_subjournal: &text(5),
                voucher: &text(6),
                sequence_type: &text(7),
                sequence: &text(8),
            },
            io::stdout().lock(),
        ),
        "agregar" if args.len() == 5 => contabilidad::ctcpl510::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        "modificar" if args.len() == 5 => contabilidad::ctcpl510::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        "eliminar" if args.len() == 9 => contabilidad::ctcpl510::eliminar(
            Path::new(&args[3]),
            contabilidad::ctcpl510::Selection {
                declaration_period: &text(4),
                voucher_subjournal: &text(5),
                voucher: &text(6),
                sequence_type: &text(7),
                sequence: &text(8),
            },
            io::stdout().lock(),
        ),
        _ => Err(
            "usage: contable ctcpl510 crear|listar|buscar|consultar|agregar|modificar|eliminar ..."
                .into(),
        ),
    }
}

fn emitir_ctcpl530(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args[2].to_string_lossy().as_ref() {
        "crear" if args.len() == 3 => contabilidad::ctcpl530::crear(io::stdout().lock()),
        "listar" if matches!(args.len(), 4 | 5) => {
            let period = args.get(4).map(|value| value.to_string_lossy());
            contabilidad::ctcpl530::listar(
                Path::new(&args[3]),
                period.as_deref(),
                io::stdout().lock(),
            )
        }
        "buscar" if args.len() == 5 => {
            contabilidad::ctcpl530::buscar(Path::new(&args[3]), &text(4), io::stdout().lock())
        }
        "consultar" if args.len() == 9 => contabilidad::ctcpl530::consultar(
            Path::new(&args[3]),
            contabilidad::ctcpl530::Selection {
                rectified_period: &text(4),
                original_subjournal: &text(5),
                original_voucher: &text(6),
                sequence_type: &text(7),
                sequence: &text(8),
            },
            io::stdout().lock(),
        ),
        "agregar" if args.len() == 5 => contabilidad::ctcpl530::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        "modificar" if args.len() == 5 => contabilidad::ctcpl530::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        "eliminar" if args.len() == 9 => contabilidad::ctcpl530::eliminar(
            Path::new(&args[3]),
            contabilidad::ctcpl530::Selection {
                rectified_period: &text(4),
                original_subjournal: &text(5),
                original_voucher: &text(6),
                sequence_type: &text(7),
                sequence: &text(8),
            },
            io::stdout().lock(),
        ),
        _ => Err(
            "usage: contable ctcpl530 crear|listar|buscar|consultar|agregar|modificar|eliminar ..."
                .into(),
        ),
    }
}

fn ejecutar_ctregv12(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args[2].to_string_lossy().as_ref() {
        "crear" if args.len() == 3 => contabilidad::ctregv12::crear(io::stdout().lock()),
        "listar" if args.len() == 4 => {
            contabilidad::ctregv12::listar(Path::new(&args[3]), io::stdout().lock())
        }
        "buscar" if args.len() == 5 => {
            contabilidad::ctregv12::buscar(Path::new(&args[3]), &text(4), io::stdout().lock())
        }
        "consultar" if args.len() == 7 => contabilidad::ctregv12::consultar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            io::stdout().lock(),
        ),
        "modificar" if args.len() == 8 => contabilidad::ctregv12::modificar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            Path::new(&args[7]),
            io::stdout().lock(),
        ),
        _ => Err("usage: contable ctregv12 crear|listar|buscar|consultar|modificar ...".into()),
    }
}

fn ejecutar_ctregv14(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args[2].to_string_lossy().as_ref() {
        "consultar" if args.len() == 7 => contabilidad::ctregv14::consultar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            io::stdout().lock(),
        ),
        "modificar" if args.len() == 8 => contabilidad::ctregv14::modificar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            Path::new(&args[7]),
            io::stdout().lock(),
        ),
        _ => Err("usage: contable ctregv14 consultar|modificar ...".into()),
    }
}

fn emitir_ctregv11(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 11 | 12) {
        return Err("usage: contable ctregv11 JOURNAL.csv RECEIVABLE_ACCOUNTS.csv SALES_DOCUMENTS.csv SALES_SUBJOURNALS.csv SALES_ACCOUNTS.csv YYYY-MM RECALCULATION(normal|adjusted|none) CENTS_ADJUSTMENT|- STATES.csv [SALES_SETTINGS.csv|-]".into());
    }
    let adjustment = if args[9] == "-" {
        String::new()
    } else {
        args[9].to_string_lossy().into_owned()
    };
    let month = args[7].to_string_lossy().into_owned();
    let recalculate_base = args[8].to_string_lossy().into_owned();
    let selection = contabilidad::ctregv11::Selection {
        month: &month,
        recalculate_base: &recalculate_base,
        cents_adjustment: &adjustment,
    };
    let inputs = (
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
    );
    let sales_settings = args
        .get(11)
        .filter(|path| path.as_os_str() != "-")
        .map(Path::new);
    contabilidad::ctregv11::generar(
        inputs.0,
        inputs.1,
        inputs.2,
        inputs.3,
        inputs.4,
        sales_settings,
        Path::new(&args[10]),
        selection,
        io::stdout().lock(),
    )
}

fn emitir_ctregv13(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    emitir_registro_ventas(args, "ctregv13")
}

fn emitir_ctregv15(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 10 {
        return Err("usage: contable ctregv15 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) PRINT_VOUCHER_NUMBER(S|N) PRINT_DATETIME(S|N) SUBJOURNAL_SUMMARY(S|N) COMPANY".into());
    }
    contabilidad::ctregv15::emitir(
        Path::new(&args[2]),
        contabilidad::ctregv15::Selection {
            month: &args[3].to_string_lossy(),
            currency: &args[4].to_string_lossy(),
            order: &args[5].to_string_lossy(),
            print_voucher_number: &args[6].to_string_lossy(),
            print_datetime: &args[7].to_string_lossy(),
            subjournal_summary: &args[8].to_string_lossy(),
            company: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregv16(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 8 {
        return Err("usage: contable ctregv16 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) COMPANY".into());
    }
    contabilidad::ctregv16::emitir(
        Path::new(&args[2]),
        contabilidad::ctregv16::Selection {
            month: &args[3].to_string_lossy(),
            currency: &args[4].to_string_lossy(),
            order: &args[5].to_string_lossy(),
            total_by_date: &args[6].to_string_lossy(),
            company: &args[7].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregv17(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 10 {
        return Err("usage: contable ctregv17 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)".into());
    }
    contabilidad::ctregv17::emitir(
        Path::new(&args[2]),
        contabilidad::ctregv17::Selection {
            month: &args[3].to_string_lossy(),
            currency: &args[4].to_string_lossy(),
            order: &args[5].to_string_lossy(),
            total_by_date: &args[6].to_string_lossy(),
            company: &args[7].to_string_lossy(),
            company_extended: &args[8].to_string_lossy(),
            use_extended_company: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregv18(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 9 {
        return Err("usage: contable ctregv18 SALES_REGISTER.csv YYYY-MM ORDER(1-6) TOTAL_BY_DATE(S|N) PRINT_VOUCHER_NUMBER(S|N) PRINT_DATETIME(S|N) COMPANY".into());
    }
    contabilidad::ctregv18::emitir(
        Path::new(&args[2]),
        contabilidad::ctregv18::Selection {
            month: &args[3].to_string_lossy(),
            order: &args[4].to_string_lossy(),
            total_by_date: &args[5].to_string_lossy(),
            print_voucher_number: &args[6].to_string_lossy(),
            print_datetime: &args[7].to_string_lossy(),
            company: &args[8].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregv19(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 9 {
        return Err("usage: contable ctregv19 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) PRINT_DATETIME(S|N) COMPANY".into());
    }
    contabilidad::ctregv19::emitir(
        Path::new(&args[2]),
        contabilidad::ctregv19::Selection {
            month: &args[3].to_string_lossy(),
            currency: &args[4].to_string_lossy(),
            order: &args[5].to_string_lossy(),
            total_by_date: &args[6].to_string_lossy(),
            print_datetime: &args[7].to_string_lossy(),
            company: &args[8].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregv20(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 8 {
        return Err("usage: contable ctregv20 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) COMPANY".into());
    }
    contabilidad::ctregv20::emitir(
        Path::new(&args[2]),
        contabilidad::ctregv20::Selection {
            month: &args[3].to_string_lossy(),
            currency: &args[4].to_string_lossy(),
            order: &args[5].to_string_lossy(),
            total_by_date: &args[6].to_string_lossy(),
            company: &args[7].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregv21(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 10 {
        return Err("usage: contable ctregv21 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)".into());
    }
    let extended_company = if args[8] == "-" {
        String::new()
    } else {
        args[8].to_string_lossy().into_owned()
    };
    contabilidad::ctregv21::emitir(
        Path::new(&args[2]),
        contabilidad::ctregv21::Selection {
            month: &args[3].to_string_lossy(),
            currency: &args[4].to_string_lossy(),
            order: &args[5].to_string_lossy(),
            total_by_date: &args[6].to_string_lossy(),
            company: &args[7].to_string_lossy(),
            company_extended: &extended_company,
            use_extended_company: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctregv33(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    emitir_registro_ventas(args, "ctregv33")
}

fn emitir_ctlist13(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    emitir_comparativo_ventas_por_cliente(args, "ctlist13")
}

fn emitir_ventas_por_cliente(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    emitir_comparativo_ventas_por_cliente(args, "ventas-por-cliente")
}

fn emitir_comparativo_ventas_por_cliente(
    args: &[std::ffi::OsString],
    command: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() < 6 {
        return Err(format!("usage: contable {command} MN|US YYYY-MM_START YYYY-MM_END SALES_REGISTER.csv... (one archive per month, in order)").into());
    }
    let archives = args[5..]
        .iter()
        .map(std::path::PathBuf::from)
        .collect::<Vec<_>>();
    contabilidad::ctlist13::emitir(
        &archives,
        contabilidad::ctlist13::Selection {
            currency: &args[2].to_string_lossy(),
            month_start: &args[3].to_string_lossy(),
            month_end: &args[4].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_registro_ventas(
    args: &[std::ffi::OsString],
    report: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 11 {
        return Err(format!("usage: contable {report} SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) SUBJOURNAL_SUMMARY(S|N) COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)").into());
    }
    let extended_company = if args[9] == "-" {
        String::new()
    } else {
        args[9].to_string_lossy().into_owned()
    };
    let selection = contabilidad::ctregv13::Selection {
        month: &args[3].to_string_lossy(),
        currency: &args[4].to_string_lossy(),
        order: &args[5].to_string_lossy(),
        total_by_date: &args[6].to_string_lossy(),
        subjournal_summary: &args[7].to_string_lossy(),
        company: &args[8].to_string_lossy(),
        company_extended: &extended_company,
        use_extended_company: &args[10].to_string_lossy(),
    };
    match report {
        "ctregv13" => {
            contabilidad::ctregv13::emitir(Path::new(&args[2]), selection, io::stdout().lock())
        }
        "ctregv33" => {
            contabilidad::ctregv33::emitir(Path::new(&args[2]), selection, io::stdout().lock())
        }
        _ => unreachable!("report route is registered explicitly"),
    }
}

fn emitir_ctcpl514(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    emitir_ple_141(args, "ctcpl514")
}

fn emitir_ctple514(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    emitir_ple_141(args, "ctple514")
}

fn emitir_ctplec11(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    const COMMAND: &str = "ctplec11";
    if !matches!(args.len(), 8 | 9) {
        return Err(format!("usage: contable {COMMAND} SALES_REGISTER.csv VOUCHER_MAP.csv SALES_ADDITIONS.csv YYYY-MM RUC OUTPUT_DIR [GENERAL|RER]").into());
    }
    contabilidad::ctplec11::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        Path::new(&args[7]),
        parse_ctcpl514_regimen(args)?,
        io::stdout().lock(),
    )
}

fn emitir_ctple515(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    emitir_ple_142(args, "ctple515")
}

fn emitir_ctcpl514_simplificado(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    emitir_ple_142(args, "ctcpl514-simplificado")
}

fn emitir_ple_141(
    args: &[std::ffi::OsString],
    command: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 8 | 9) {
        return Err(format!("usage: contable {command} SALES_REGISTER.csv VOUCHER_MAP.csv SALES_ADDITIONS.csv YYYY-MM RUC OUTPUT_DIR [GENERAL|RER]").into());
    }
    contabilidad::ctple514::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        Path::new(&args[7]),
        parse_ctcpl514_regimen(args)?,
        io::stdout().lock(),
    )
}

fn emitir_ple_142(
    args: &[std::ffi::OsString],
    command: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 8 | 9) {
        return Err(format!("usage: contable {command} SALES_REGISTER.csv VOUCHER_MAP.csv SALES_ADDITIONS.csv YYYY-MM RUC OUTPUT_DIR [GENERAL|RER]").into());
    }
    contabilidad::ctple515::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        Path::new(&args[7]),
        parse_ctcpl514_regimen(args)?,
        io::stdout().lock(),
    )
}

fn parse_ctcpl514_regimen(
    args: &[std::ffi::OsString],
) -> Result<contabilidad::ctcpl514::Regimen, Box<dyn std::error::Error>> {
    match args
        .get(8)
        .map(|value| value.to_string_lossy().into_owned())
        .as_deref()
    {
        None | Some("GENERAL") => Ok(contabilidad::ctcpl514::Regimen::General),
        Some("RER") => Ok(contabilidad::ctcpl514::Regimen::Rer),
        Some(_) => Err("regime must be GENERAL or RER".into()),
    }
}

fn emitir_ctcpl533(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str = "usage: contable ctcpl533 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv VOUCHER_MAP.csv PLE_METADATA.csv YYYY-MM MN|US RUC OUTPUT_DIR [--journal JOURNAL.csv --accounts ACCOUNTS.csv]";
    if args.len() != 10 && args.len() != 14 {
        return Err(USAGE.into());
    }
    if args.len() == 14 {
        if args[10] != "--journal" || args[12] != "--accounts" {
            return Err(USAGE.into());
        }
        return contabilidad::ctcpl533::emitir_con_cuentas(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            Path::new(&args[11]),
            Path::new(&args[13]),
            io::stdout().lock(),
        );
    }
    contabilidad::ctcpl533::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        Path::new(&args[9]),
        io::stdout().lock(),
    )
}

fn emitir_ctlib581(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str = "usage: contable ctlib581 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv VOUCHER_MAP.csv PLE_METADATA.csv YYYY-MM MN|US RUC OUTPUT_DIR [--journal JOURNAL.csv --accounts ACCOUNTS.csv]";
    if args.len() != 10 && args.len() != 14 {
        return Err(USAGE.into());
    }
    if args.len() == 14 {
        if args[10] != "--journal" || args[12] != "--accounts" {
            return Err(USAGE.into());
        }
        return contabilidad::ctlib581::emitir_con_cuentas(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            Path::new(&args[11]),
            Path::new(&args[13]),
            io::stdout().lock(),
        );
    }
    contabilidad::ctlib581::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        Path::new(&args[9]),
        io::stdout().lock(),
    )
}

fn emitir_ctplec33(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str = "usage: contable ctplec33 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv VOUCHER_MAP.csv PLE_METADATA.csv YYYY-MM MN|US RUC OUTPUT_DIR [--journal JOURNAL.csv --accounts ACCOUNTS.csv]";
    if args.len() != 10 && args.len() != 14 {
        return Err(USAGE.into());
    }
    if args.len() == 14 {
        if args[10] != "--journal" || args[12] != "--accounts" {
            return Err(USAGE.into());
        }
        return contabilidad::ctplec33::emitir_con_cuentas(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            Path::new(&args[11]),
            Path::new(&args[13]),
            io::stdout().lock(),
        );
    }
    contabilidad::ctplec33::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        Path::new(&args[9]),
        io::stdout().lock(),
    )
}

fn ejecutar_ctlibc82(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctlibc82;
    let command = args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned());
    let value = |index: usize| args[index].to_string_lossy();
    match (command.as_deref(), args.len()) {
        (Some("inicializar"), 3) => ctlibc82::inicializar(io::stdout().lock()),
        (Some("plantilla"), 3) => ctlibc82::plantilla(io::stdout().lock()),
        (Some("listar"), 5) => {
            ctlibc82::listar(Path::new(&args[3]), &value(4), io::stdout().lock())
        }
        (Some("consultar"), 9) => ctlibc82::consultar(
            Path::new(&args[3]),
            &value(4),
            &value(5),
            &value(6),
            &value(7),
            &value(8),
            io::stdout().lock(),
        ),
        (Some("agregar"), 6) => ctlibc82::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &value(5),
            io::stdout().lock(),
        ),
        (Some("modificar"), 10) => ctlibc82::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &value(5),
            &value(6),
            &value(7),
            &value(8),
            &value(9),
            io::stdout().lock(),
        ),
        (Some("eliminar"), 9) => ctlibc82::eliminar(
            Path::new(&args[3]),
            &value(4),
            &value(5),
            &value(6),
            &value(7),
            &value(8),
            io::stdout().lock(),
        ),
        _ => Err(concat!(
            "usage: contable ctlibc82 inicializar | plantilla | ",
            "listar CTLIBC82.csv YYYY-MM | ",
            "consultar CTLIBC82.csv YYYY-MM ORIGINAL_PERIOD ORIGINAL_VOUCHER ",
            "DOCUMENT_TYPE DOCUMENT_NUMBER | ",
            "agregar CTLIBC82.csv ENTRY.csv YYYY-MM | ",
            "modificar CTLIBC82.csv ENTRY.csv YYYY-MM ORIGINAL_PERIOD ",
            "ORIGINAL_VOUCHER DOCUMENT_TYPE DOCUMENT_NUMBER | ",
            "eliminar CTLIBC82.csv YYYY-MM ORIGINAL_PERIOD ORIGINAL_VOUCHER ",
            "DOCUMENT_TYPE DOCUMENT_NUMBER"
        )
        .into()),
    }
}

fn ejecutar_ctrgnd01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctrgnd01;
    let command = args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned());
    match (command.as_deref(), args.len()) {
        (Some("inicializar"), 3) => ctrgnd01::inicializar(io::stdout().lock()),
        (Some("plantilla"), 3) => ctrgnd01::plantilla(io::stdout().lock()),
        (Some("plantilla-comprobante"), 4) => {
            ctrgnd01::plantilla_comprobante(Path::new(&args[3]), io::stdout().lock())
        }
        (Some("documentos-igv"), 4) => {
            ctrgnd01::importar_documentos_igv(Path::new(&args[3]), io::stdout().lock())
        }
        (Some("listar"), 4) => ctrgnd01::listar(Path::new(&args[3]), "", io::stdout().lock()),
        (Some("listar"), 5) => ctrgnd01::listar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("consultar"), 8) => ctrgnd01::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some("validar"), 7 | 8) => {
            let optional_path = |index: usize| {
                args.get(index)
                    .filter(|value| value.to_string_lossy() != "-")
                    .map(|value| Path::new(value))
            };
            ctrgnd01::validar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                optional_path(7),
                io::stdout().lock(),
            )
        }
        (Some("eliminar-comprobante"), 12) => ctrgnd01::eliminar_comprobante(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
        ),
        (Some("registrar"), 23 | 24 | 25) => {
            if args[11].to_string_lossy() == "-" {
                return Err("ANNEXES.csv is required for CTGND registration".into());
            }
            let optional_path = |index: usize| {
                args.get(index)
                    .filter(|value| value.to_string_lossy() != "-")
                    .map(|value| Path::new(value))
            };
            ctrgnd01::registrar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[20]),
                Path::new(&args[21]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                optional_path(10),
                Path::new(&args[11]),
                optional_path(12),
                Path::new(&args[18]),
                Path::new(&args[19]),
                Path::new(&args[13]),
                Path::new(&args[14]),
                Path::new(&args[15]),
                Path::new(&args[16]),
                Path::new(&args[17]),
                Path::new(&args[22]),
                optional_path(23),
                optional_path(24),
                io::stdout().lock(),
            )
        }
        _ => Err(CTRGND01_USAGE.into()),
    }
}

fn ejecutar_ctrgnd02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let command = args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned());
    match (command.as_deref(), args.len()) {
        (Some("comprobante"), 7) => contabilidad::ctrgnd02::consultar_comprobante(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(CTRGND02_USAGE.into()),
    }
}

fn ejecutar_ctrgnd03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    match (
        args.get(2)
            .map(|value| value.to_string_lossy().into_owned())
            .as_deref(),
        args.len(),
    ) {
        (Some("emitir"), 7) => contabilidad::ctrgnd03::emitir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            io::stdout().lock(),
        ),
        _ => Err("usage: contable ctrgnd03 emitir PLE82.csv YYYY-MM RUC OUTPUT_DIR".into()),
    }
}

fn emitir_ctcpl534(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 12 {
        return Err("usage: contable ctcpl534 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv VOUCHER_MAP.csv PLE_METADATA.csv YYYY-MM MN|US 8.1|8.3 GENERAL|RER RUC OUTPUT_DIR".into());
    }
    contabilidad::ctcpl534::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        Path::new(&args[11]),
        io::stdout().lock(),
    )
}

fn emitir_ctlib582(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 11 {
        return Err("usage: contable ctlib582 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv VOUCHER_MAP.csv PLE_METADATA.csv YYYY-MM MN|US GENERAL|RER RUC OUTPUT_DIR".into());
    }
    contabilidad::ctlib582::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        "8.3",
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        Path::new(&args[10]),
        io::stdout().lock(),
    )
}

fn ejecutar_ctdetr01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 8 || args[2] != "migrar" {
        return Err("usage: contable ctdetr01 migrar GENERAL_TABLES.csv ACCOUNTS.csv ANNEXES.csv VOUCHER_DETAILS.csv OUTPUT_DIR".into());
    }
    contabilidad::ctdetr01::migrar(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        io::stdout().lock(),
    )?;
    Ok(())
}

fn ejecutar_ctback01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    match args.get(2).and_then(|command| command.to_str()) {
        Some("crear") if args.len() == 5 => contabilidad::ctback01::crear(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        Some("crear-lote") if args.len() == 5 => contabilidad::ctback01::crear_lote(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        Some("verificar") if args.len() == 4 => {
            contabilidad::ctback01::verificar(Path::new(&args[3]), io::stdout().lock())
        }
        Some("restaurar") if args.len() == 5 => contabilidad::ctback01::restaurar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        _ => Err(
            "usage: contable ctback01 crear DATASET_DIR BACKUP.zip | crear-lote SELECTION.csv NEW_BACKUP_DIR | verificar BACKUP.zip | restaurar BACKUP.zip NEW_DATASET_DIR".into(),
        ),
    }
}

fn ejecutar_transferir_configuracion(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    match args.get(2).and_then(|command| command.to_str()) {
        Some("exportar") if args.len() == 8 => {
            contabilidad::transferencia_configuracion::exportar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                io::stdout().lock(),
            )?;
            Ok(())
        }
        Some("verificar") if args.len() == 4 => {
            contabilidad::transferencia_configuracion::verificar(
                Path::new(&args[3]),
                io::stdout().lock(),
            )?;
            Ok(())
        }
        Some("cargar") if args.len() == 5 => {
            contabilidad::transferencia_configuracion::importar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                io::stdout().lock(),
            )?;
            Ok(())
        }
        _ => Err("usage: contable transferir-configuracion exportar BUNDLE_DIR ACCOUNTS.csv ANNEXES.csv EXCHANGE_RATES.csv GENERAL_TABLES.csv | verificar BUNDLE_DIR | cargar BUNDLE_DIR NEW_DATASET_DIR".into()),
    }
}

fn emitir_ctcpl535(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 7 {
        return Err("usage: contable ctcpl535 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv YYYY-MM MN|US ORDER(1-6)".into());
    }
    contabilidad::ctcpl535::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        &args[4].to_string_lossy(),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctplec22(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 12 {
        return Err("usage: contable ctplec22 SALES_REGISTER.csv SALES_ADDITIONALS.csv YYYY-MM MN|US ORDER(1,2,4,5) TOTAL_BY_DATE(S|N) SUBJOURNAL_SUMMARY(S|N) COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)".into());
    }
    let extended_company = if args[10] == "-" {
        String::new()
    } else {
        args[10].to_string_lossy().into_owned()
    };
    contabilidad::ctplec22::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        contabilidad::ctplec22::Selection {
            month: &args[4].to_string_lossy(),
            currency: &args[5].to_string_lossy(),
            order: &args[6].to_string_lossy(),
            total_by_date: &args[7].to_string_lossy(),
            subjournal_summary: &args[8].to_string_lossy(),
            company: &args[9].to_string_lossy(),
            company_extended: &extended_company,
            use_extended_company: &args[11].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctple51(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctple51::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        Path::new(&args[12]),
        io::stdout().lock(),
    )
}

fn emitir_ctplec51(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctplec51::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        Path::new(&args[12]),
        io::stdout().lock(),
    )
}

fn emitir_ctple551(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctple551::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        Path::new(&args[12]),
        io::stdout().lock(),
    )
}

fn emitir_ctple553(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctple553::emitir(
        Path::new(&args[7]),
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        Path::new(&args[13]),
        io::stdout().lock(),
    )
}

fn emitir_ctple52(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctple52::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        Path::new(&args[12]),
        io::stdout().lock(),
    )
}

fn emitir_ctple552(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctple552::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        Path::new(&args[12]),
        io::stdout().lock(),
    )
}

fn emitir_ctple561(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctple561::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        Path::new(&args[12]),
        io::stdout().lock(),
    )
}

fn emitir_ctple562(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctple562::emitir(
        Path::new(&args[7]),
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        Path::new(&args[13]),
        io::stdout().lock(),
    )
}

fn emitir_ctplec61(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctplec61::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        Path::new(&args[12]),
        io::stdout().lock(),
    )
}

fn emitir_ctplec52(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctplec52::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        Path::new(&args[12]),
        io::stdout().lock(),
    )
}

fn emitir_ctple61(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctple61::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        Path::new(&args[12]),
        io::stdout().lock(),
    )
}

fn emitir_ctcpl557(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctcpl557::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        optional_path(args, 6),
        contabilidad::ctcpl557::Selection {
            currency: &args[7].to_string_lossy(),
            glosa: &args[8].to_string_lossy(),
            diario: &args[9].to_string_lossy(),
            simplificado: &args[10].to_string_lossy(),
            mayor: &args[11].to_string_lossy(),
            include_order_accounts: &args[12].to_string_lossy(),
            chart_diario: &args[13].to_string_lossy(),
            chart_simplificado: &args[14].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdiar01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let voucher_totals = args.get(7).map(|value| value.to_string_lossy());
    contabilidad::ctdiar01::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::ctdiar01::Selection {
            subjournal_start: &args[5].to_string_lossy(),
            subjournal_end: &args[6].to_string_lossy(),
            voucher_totals: voucher_totals.as_deref().unwrap_or("S"),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcost09(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && args.len() != 14 {
        return Err("extra reference arguments require --references".into());
    }
    if references.is_some_and(|index| index != 14) {
        return Err("--references must follow the report options".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctcost09::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        contabilidad::ctcost09::Selection {
            month: &args[9].to_string_lossy(),
            currency: &args[10].to_string_lossy(),
            center_start: &args[11].to_string_lossy(),
            center_end: &args[12].to_string_lossy(),
            mode: &args[13].to_string_lossy(),
        },
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_ctcost41(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let states = optional_path(args, 6);
    contabilidad::ctcost41::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        states,
        contabilidad::ctcost41::Selection {
            date_start: &args[7].to_string_lossy(),
            date_end: &args[8].to_string_lossy(),
            center_start: &args[9].to_string_lossy(),
            center_end: &args[10].to_string_lossy(),
            area_start: &args[11].to_string_lossy(),
            area_end: &args[12].to_string_lossy(),
            change_sign: &args[13].to_string_lossy(),
            glosa: &args[14].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcost42(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctcost42::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        contabilidad::ctcost42::Selection {
            date_start: &args[6].to_string_lossy(),
            date_end: &args[7].to_string_lossy(),
            center_start: &args[8].to_string_lossy(),
            center_end: &args[9].to_string_lossy(),
            area_start: &args[10].to_string_lossy(),
            area_end: &args[11].to_string_lossy(),
            change_sign: &args[12].to_string_lossy(),
            page_break: &args[13].to_string_lossy(),
            spacing: &args[14].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcost43(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let states = optional_path(args, 5);
    contabilidad::ctcost43::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        states,
        contabilidad::ctcost43::Selection {
            date_start: &args[6].to_string_lossy(),
            date_end: &args[7].to_string_lossy(),
            center_start: &args[8].to_string_lossy(),
            center_end: &args[9].to_string_lossy(),
            account_start: &args[10].to_string_lossy(),
            account_end: &args[11].to_string_lossy(),
            change_sign: &args[12].to_string_lossy(),
            glosa: &args[13].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcost44(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctcost44::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        &args[7].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctpvc01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctpvc01::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        contabilidad::ctpvc01::Selection {
            annex_type: &args[7].to_string_lossy(),
            account_start: &args[8].to_string_lossy(),
            account_end: &args[9].to_string_lossy(),
            annex_start: &args[10].to_string_lossy(),
            annex_end: &args[11].to_string_lossy(),
            center_start: &args[12].to_string_lossy(),
            center_end: &args[13].to_string_lossy(),
            date_start: &args[14].to_string_lossy(),
            date_end: &args[15].to_string_lossy(),
            summarized: &args[16].to_string_lossy(),
            include_reference: &args[17].to_string_lossy(),
            order: &args[18].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn ejecutar_ctcomp01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctcomp01;
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "inicializar" => {
            ctcomp01::inicializar(&args[3].to_string_lossy(), io::stdout().lock())
        }
        (Some(command), 5) if command == "importar-detraccion" => ctcomp01::importar_detraccion(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        (Some(command), 5) if command == "importar-igv-contado" => ctcomp01::importar_igv_contado(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        (Some(command), 5) if command == "importar-anexo-referencia" => {
            ctcomp01::importar_anexo_referencia(
                Path::new(&args[3]),
                Path::new(&args[4]),
                io::stdout().lock(),
            )
        }
        (Some(command), 5) if command == "importar-cuentas-igv-isc" => {
            ctcomp01::importar_cuentas_igv_isc(
                Path::new(&args[3]),
                Path::new(&args[4]),
                io::stdout().lock(),
            )
        }
        (Some(command), 5) if command == "importar-proveedor-tasa-igv" => {
            ctcomp01::importar_proveedor_tasa_igv(
                Path::new(&args[3]),
                Path::new(&args[4]),
                io::stdout().lock(),
            )
        }
        (Some(command), 5) if command == "importar-percepcion" => ctcomp01::importar_percepcion(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        (Some(command), 8) if command == "aplicar-equivalencias" => {
            ctcomp01::aplicar_equivalencias(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                io::stdout().lock(),
            )
        }
        (Some(command), 5 | 6) if command == "listar" => {
            let query = args
                .get(5)
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default();
            ctcomp01::listar(
                &args[3].to_string_lossy(),
                Path::new(&args[4]),
                &query,
                io::stdout().lock(),
            )
        }
        (Some(command), count) if command == "agregar" && count >= 6 => {
            let fields: Vec<_> = args[5..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            ctcomp01::agregar(
                &args[3].to_string_lossy(),
                Path::new(&args[4]),
                &fields,
                io::stdout().lock(),
            )
        }
        (Some(command), count) if command == "modificar" && count >= 7 => {
            let fields: Vec<_> = args[6..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            ctcomp01::modificar(
                &args[3].to_string_lossy(),
                Path::new(&args[4]),
                &args[5].to_string_lossy(),
                &fields,
                io::stdout().lock(),
            )
        }
        (Some(command), 6) if command == "eliminar" => ctcomp01::eliminar(
            &args[3].to_string_lossy(),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some(command), count) if command == "configurar" && matches!(count, 11 | 14 | 15 | 16) => {
            let fields: Vec<_> = args[4..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            ctcomp01::configurar(Path::new(&args[3]), &fields, io::stdout().lock())
        }
        (Some(command), 13) if command == "configurar-formato-8-1" => {
            let fields: Vec<_> = args[4..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            ctcomp01::configurar_formato81(Path::new(&args[3]), &fields, io::stdout().lock())
        }
        (Some(command), 13) if command == "validar" => ctcomp01::validar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            io::stdout().lock(),
        ),
        (Some(command), 14) if command == "validar" => ctcomp01::validar_con_subdiarios_contado(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            optional_path(&args, 13),
            io::stdout().lock(),
        ),
        (Some(command), 15) if command == "validar" => ctcomp01::validar_con_catalogos_contado(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            optional_path(&args, 13),
            Some(Path::new(&args[14])),
            None,
            io::stdout().lock(),
        ),
        (Some(command), 16) if command == "validar" => ctcomp01::validar_con_catalogos_contado(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            optional_path(&args, 13),
            optional_path(&args, 14),
            Some(Path::new(&args[15])),
            io::stdout().lock(),
        ),
        _ => Err(CTCOMP01_USAGE.into()),
    }
}

const CTCOMP01_USAGE: &str = "contable ctcomp01 inicializar cuentas|documentos|subdiarios|subdiarios-contado|cuentas-contado|documentos-contado|parametros|gastos-inafectos|otros-impuestos|formato-8-1 | importar-detraccion SETTINGS.csv RAW_CTG.csv | importar-proveedor-tasa-igv SETTINGS.csv RAW_CTG.csv | importar-cuentas-igv-isc SETTINGS.csv RAW_CTG.csv | importar-percepcion SETTINGS.csv RAW_CTG.csv | importar-igv-contado SETTINGS.csv RAW_CTG.csv | importar-anexo-referencia SETTINGS.csv RAW_CTG.csv | aplicar-equivalencias SETTINGS.csv CTUTIL50_UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv | listar CATALOG CSV [QUERY] | agregar CATALOG CSV FIELDS... | modificar CATALOG CSV KEY FIELDS... | eliminar CATALOG CSV KEY | configurar SETTINGS.csv GENERIC_SUPPLIER ISC_ACCOUNT IGV_ACCOUNT IGV_RATE CASH_IGV_ACCOUNT REFERENCE_ANNEX PERCEPTION_ACCOUNT DETRACTION_ACCOUNT DETRACTION_DOCUMENT DETRACTION_MINIMUM DETRACTION_SIDE REFERENCE_ANNEX_TYPE | configurar-formato-8-1 COLUMNS.csv BASCOL1_VALUE BASCOL2_VALUE BASCOL3_VALUE ISC_VALUE OTROST_VALUE CPAGOND_VALUE DETRAC_VALUE RETIR15_VALUE ICBPER_VALUE | validar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS SETTINGS UNAFFECTED_ACCOUNTS OTHER_TAX_ACCOUNTS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS [CASH_PURCHASE_SUBJOURNALS [CASH_PURCHASE_ACCOUNTS [CASH_PURCHASE_DOCUMENT_TYPES]]]";

fn ejecutar_ctcond01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctcond01;
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "inicializar" => {
            ctcond01::inicializar(&args[3].to_string_lossy(), io::stdout().lock())
        }
        (Some(command), 5 | 6) if command == "listar" => {
            let query = args
                .get(5)
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default();
            ctcond01::listar(
                &args[3].to_string_lossy(),
                Path::new(&args[4]),
                &query,
                io::stdout().lock(),
            )
        }
        (Some(command), count) if command == "agregar" && count >= 6 => {
            let fields: Vec<_> = args[5..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            ctcond01::agregar(
                &args[3].to_string_lossy(),
                Path::new(&args[4]),
                &fields,
                io::stdout().lock(),
            )
        }
        (Some(command), count) if command == "modificar" && count >= 7 => {
            let fields: Vec<_> = args[6..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            ctcond01::modificar(
                &args[3].to_string_lossy(),
                Path::new(&args[4]),
                &args[5].to_string_lossy(),
                &fields,
                io::stdout().lock(),
            )
        }
        (Some(command), 6) if command == "eliminar" => ctcond01::eliminar(
            &args[3].to_string_lossy(),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some(command), 6) if command == "configurar" => {
            let fields: Vec<_> = args[4..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            ctcond01::configurar(Path::new(&args[3]), &fields, io::stdout().lock())
        }
        (Some(command), 13) if command == "validar" => ctcond01::validar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            io::stdout().lock(),
        ),
        _ => Err(CTCOND01_USAGE.into()),
    }
}

const CTCOND01_USAGE: &str = "contable ctcond01 inicializar documentos|subdiarios|parametros|otros-impuestos|monedas-referencia|cuentas-gasto | listar CATALOG CSV [QUERY] | agregar CATALOG CSV FIELDS... | modificar CATALOG CSV KEY FIELDS... | eliminar CATALOG CSV KEY | configurar SETTINGS.csv INCOME_TAX_ACCOUNT BENEFICIARY_ANNEX_TYPE | validar DOCUMENTS SUBJOURNALS SETTINGS OTHER_TAXES REFERENCE_CURRENCIES EXPENSES ACCOUNTS ANNEX_TYPES DOCUMENT_TYPES SUBJOURNAL_CATALOG";
const CTRGND01_USAGE: &str = "contable ctrgnd01 inicializar | plantilla | plantilla-comprobante VOUCHER_TEMPLATE.csv | documentos-igv GENERAL_TABLES.csv | listar CTGND.csv [QUERY] | consultar CTGND.csv SUBJOURNAL VOUCHER ND_TIPREG ND_CTIPORG | validar CTGND.csv NONDOM_DOCUMENTS.csv NONDOM_SUBJOURNALS.csv REFERENCE_CURRENCIES.csv [IGV_DOCUMENTS.csv|-] | eliminar-comprobante PERIODS STATES JOURNAL CTGND.csv SUBJOURNAL VOUCHER JOURNAL_OUT STATES_OUT CTGND_OUT | registrar PERIODS STATES JOURNAL VOUCHER ACCOUNTS SUBJOURNALS NONDOM_SUBJOURNALS COST_CENTERS|- ANNEXES.csv DOCUMENT_TYPES|- NONDOM_DOCUMENTS REFERENCE_CURRENCIES NONDOM_OTHER_TAXES NONDOM_EXPENSES NONDOM_SETTINGS CTGND ENTRY JOURNAL_OUT STATES_OUT CTGND_OUT [IGV_DOCUMENTS.csv|-] [AREAS.csv|-]";
const CTRGND02_USAGE: &str =
    "contable ctrgnd02 comprobante CTGND.csv JOURNAL.csv SUBJOURNAL VOUCHER";

fn ejecutar_ctcias(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctcias;
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 3) if command == "inicializar" => ctcias::inicializar(io::stdout().lock()),
        (Some(command), 4 | 5) if command == "listar" => {
            let query = args
                .get(4)
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default();
            ctcias::listar(Path::new(&args[3]), &query, io::stdout().lock())
        }
        (Some(command), 5) if command == "consultar" => ctcias::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some(command), 16) if command == "agregar" => {
            let fields: Vec<_> = args[4..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            ctcias::agregar(Path::new(&args[3]), &fields, io::stdout().lock())
        }
        (Some(command), 16) if command == "modificar" => {
            let fields: Vec<_> = args[5..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            ctcias::modificar(
                Path::new(&args[3]),
                &args[4].to_string_lossy(),
                &fields,
                io::stdout().lock(),
            )
        }
        (Some(command), 6) if command == "nuevo-ejercicio" => ctcias::nuevo_ejercicio(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some(command), 6) if command == "preparar-plan" => {
            let data_root = args[5].to_string_lossy();
            let data_root = (data_root != "-").then(|| Path::new(args[5].as_os_str()));
            ctcias::preparar_plan(
                Path::new(&args[3]),
                &args[4].to_string_lossy(),
                data_root,
                io::stdout().lock(),
            )
        }
        (Some(command), 7) if command == "preparar-pcge2020" => ctcias::preparar_pcge2020(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        ),
        (Some(command), 6) if command == "migrar-anexos" => ctcias::migrar_anexos(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            Path::new(&args[5]),
            io::stdout().lock(),
        ),
        (Some(command), 6) if command == "migrar-tabla-general" => ctcias::migrar_tabla_general(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            Path::new(&args[5]),
            io::stdout().lock(),
        ),
        (Some(command), 6) if command == "rutas" => ctcias::rutas(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            Path::new(&args[5]),
            io::stdout().lock(),
        ),
        _ => Err(CTCIAS_USAGE.into()),
    }
}

const CTCIAS_USAGE: &str = "contable ctcias inicializar | listar COMPANIES.csv [QUERY] | consultar COMPANIES.csv CODE | agregar COMPANIES.csv CODE DISPLAY_NAME EXERCISE REPORT_NAME EXTENDED_NAME|- MN|US START_PERIOD RUC PLAN_TYPE shared|new|copy|pcge2011|pcge2020_csv|pcge2020_model SOURCE_CODE|- S|N | modificar COMPANIES.csv CODE DISPLAY_NAME EXERCISE REPORT_NAME EXTENDED_NAME|- MN|US START_PERIOD RUC PLAN_TYPE shared|new|copy|pcge2011|pcge2020_csv|pcge2020_model SOURCE_CODE|- S|N | nuevo-ejercicio COMPANIES.csv CODE YYYY | preparar-plan COMPANIES.csv CODE DATA_ROOT|- (DATA_ROOT required by copy, PCGE 2011 or PCGE 2020 modes) | preparar-pcge2020 COMPANIES.csv CODE TEMPLATE_ROOT DATA_ROOT | migrar-anexos COMPANIES.csv CODE DATA_ROOT | migrar-tabla-general COMPANIES.csv CODE DATA_ROOT | rutas COMPANIES.csv CODE DATA_ROOT";

fn ejecutar_parametros_ventas(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::parametros_ventas;
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "inicializar" => {
            parametros_ventas::inicializar(&args[3].to_string_lossy(), io::stdout().lock())
        }
        (Some(command), 8) if command == "aplicar-equivalencias" => {
            parametros_ventas::aplicar_equivalencias(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                io::stdout().lock(),
            )
        }
        (Some(command), 5 | 6) if command == "listar" => {
            let query = args
                .get(5)
                .map(|value| value.to_string_lossy().into_owned())
                .unwrap_or_default();
            parametros_ventas::listar(
                &args[3].to_string_lossy(),
                Path::new(&args[4]),
                &query,
                io::stdout().lock(),
            )
        }
        (Some(command), count) if command == "agregar" && count >= 6 => {
            let fields: Vec<_> = args[5..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            parametros_ventas::agregar(
                &args[3].to_string_lossy(),
                Path::new(&args[4]),
                &fields,
                io::stdout().lock(),
            )
        }
        (Some(command), count) if command == "modificar" && count >= 7 => {
            let fields: Vec<_> = args[6..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            parametros_ventas::modificar(
                &args[3].to_string_lossy(),
                Path::new(&args[4]),
                &args[5].to_string_lossy(),
                &fields,
                io::stdout().lock(),
            )
        }
        (Some(command), 6) if command == "eliminar" => parametros_ventas::eliminar(
            &args[3].to_string_lossy(),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some(command), 10) if command == "configurar" => {
            let fields: Vec<_> = args[4..]
                .iter()
                .map(|value| value.to_string_lossy().into_owned())
                .collect();
            parametros_ventas::configurar(Path::new(&args[3]), &fields, io::stdout().lock())
        }
        (Some(command), 15) if command == "validar" => parametros_ventas::validar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            Path::new(&args[13]),
            Path::new(&args[14]),
            io::stdout().lock(),
        ),
        _ => Err(PARAMETROS_VENTAS_USAGE.into()),
    }
}

fn ejecutar_parametros_generales(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "listar" => {
            contabilidad::parametros_generales::listar(Path::new(&args[3]), io::stdout().lock())
        }
        (Some(command), 6) if command == "configurar" => {
            contabilidad::parametros_generales::configurar(
                Path::new(&args[3]),
                &args[4].to_string_lossy(),
                &args[5].to_string_lossy(),
                io::stdout().lock(),
            )
        }
        _ => Err(PARAMETROS_GENERALES_USAGE.into()),
    }
}

fn ejecutar_ctpara01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "listar" => {
            contabilidad::ctpara01::listar(Path::new(&args[3]), io::stdout().lock())
        }
        (Some(command), 6) if command == "configurar" => contabilidad::ctpara01::configurar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(CTPARA01_USAGE.into()),
    }
}

fn ejecutar_ctmovi621(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 5) if command == "listar" => contabilidad::ctmovi621::listar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        (Some(command), 8) if command == "configurar" => contabilidad::ctmovi621::configurar_ahora(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some(command), 10) if command == "configurar" => contabilidad::ctmovi621::configurar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(CTMOVI621_USAGE.into()),
    }
}

fn ejecutar_tablas_generales(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4 | 5) if command == "emitir" => contabilidad::tablas_generales::emitir(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        ),
        (Some(command), 4 | 5) if command == "listar" => contabilidad::tablas_generales::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        ),
        (Some(command), 6) if command == "consultar" => contabilidad::tablas_generales::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        (Some(command), 5) if command == "agregar" => contabilidad::tablas_generales::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        ),
        (Some(command), 7) if command == "modificar" => contabilidad::tablas_generales::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            io::stdout().lock(),
        ),
        (Some(command), 6) if command == "eliminar" => contabilidad::tablas_generales::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        ),
        _ => Err(TABLAS_GENERALES_USAGE.into()),
    }
}

const PARAMETROS_GENERALES_USAGE: &str = "contable parametros-generales listar GENERAL_TABLES.csv | configurar GENERAL_TABLES.csv KEY S|N";
const CTPARA01_USAGE: &str = "contable ctpara01 listar CTG.csv | configurar CTG.csv PUGVENIE|PUDISCOS|PUDETRA|PURETE|PUAUTO|PUWSSUNA S|N | configurar CTG.csv PUMONPRE MN|US";
const CTMOVI621_USAGE: &str = "contable ctmovi621 listar CTTABL.csv PCTA.csv | configurar CTTABL.csv PCTA.csv VEN01_ACCOUNT VEN02_ACCOUNT VEN03_ACCOUNT | configurar CTTABL.csv PCTA.csv TDATE THORA VEN01_ACCOUNT VEN02_ACCOUNT VEN03_ACCOUNT";

const PARAMETROS_VENTAS_USAGE: &str = "contable ventas-parametros inicializar cuentas|documentos|subdiarios|parametros|ingresos|inafectos|tasas-igv|tasas-isc | aplicar-equivalencias SETTINGS.csv CTUTIL50_UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv | listar CATALOG CSV [QUERY] | agregar CATALOG CSV FIELDS... | modificar CATALOG CSV KEY FIELDS... | eliminar CATALOG CSV KEY | configurar SETTINGS.csv IGV_ACCOUNT ISC_ACCOUNT OTHER_NON_BASE_ACCOUNT DISCOUNT_ACCOUNT VOIDED_CLIENT GENERIC_CLIENT | validar RECEIVABLE_ACCOUNTS DOCUMENTS SUBJOURNALS SETTINGS SALES_ACCOUNTS UNAFFECTED_ACCOUNTS IGV_RATES ISC_RATES ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNAL_TABLE";

const CTMOVI08_USAGE: &str = "contable ctmovi08 STATES JOURNAL SUBJOURNAL VOUCHER_START VOUCHER_END 1|2|3 completa|media S|N";
const CTMOVI28_USAGE: &str = "contable ctmovi28 STATES JOURNAL SUBJOURNAL VOUCHER_START VOUCHER_END 1|2|3 completa|media GLOSA_CHARS";
const CTTABL03_USAGE: &str = "contable cttabl03 CTG.csv [TABLE_CODE|-]";
const CTTABL01_USAGE: &str = "contable cttabl01 tablas CTG.csv | listar CTG.csv TABLE_CODE | consultar CTG.csv TABLE_CODE CODE | agregar CTG.csv TABLE_CODE ENTRY.csv | modificar CTG.csv TABLE_CODE CODE ENTRY.csv | eliminar CTG.csv TABLE_CODE CODE";

const CTREGC27_USAGE: &str = "contable ctregc27 generar JOURNAL.csv PURCHASE_SUBJOURNALS.csv UNAFFECTED_ACCOUNTS.csv YYYY-MM MN|US (normal | sin-recalculo | ajustado CENTAVOS_AJUSTE) [--cash-document-types CASH_PURCHASE_DOCUMENT_TYPES.csv]";
const CTCOMC01_USAGE: &str = "contable ctcomc01 generar JOURNAL.csv YYYY-MM [documento|comprobante [proveedor|tipo|fecha|subdiario]]";
const DAOT_COMPRAS_USAGE: &str = concat!(
    "contable daot-compras YYYY R|D PURCHASES_01.csv PURCHASES_02.csv ... PURCHASES_12.csv [--annexes ANNEXES.csv]\n",
    "       contable daot-compras buscar WORKPAPER.csv ruc|document_number QUERY",
);
const CTPDT01_USAGE: &str =
    "contable ctpdt01 consistencia YYYY ANNEXES.csv PURCHASES_01.csv ... PURCHASES_12.csv";
const CTPDT02_USAGE: &str =
    "contable ctpdt02 consistencia YYYY ANNEXES.csv SALES_01.csv ... SALES_12.csv";
const DAOT_VENTAS_USAGE: &str = "contable daot-ventas YYYY R|D SALES_01.csv SALES_02.csv ... SALES_12.csv [--annexes ANNEXES.csv]";
const CTPD3550_USAGE: &str =
    "contable ctpd3550 YYYY RUC SALES_01.csv ... SALES_12.csv (use - for a missing month)";
const CTPDB01_USAGE: &str = concat!(
    "contable ctpdb01 PURCHASES.csv ANNEXES.csv CTG.csv YYYY-MM COMPANY_RUC\n",
    "       contable ctpdb01 ordenar PURCHASES.csv ANNEXES.csv CTG.csv YYYY-MM COMPANY_RUC\n",
    "       contable ctpdb01 consistencia PURCHASES.csv ANNEXES.csv CTG.csv YYYY-MM COMPANY_RUC\n",
    "       contable ctpdb01 buscar PURCHASES.csv ANNEXES.csv CTG.csv YYYY-MM COMPANY_RUC RUC_OR_ID\n",
    "       contable ctpdb01 soles RATES.csv PURCHASE_REVIEW.csv\n",
    "       contable ctpdb01 plantilla-pdb\n",
    "       contable ctpdb01 exportar-pdb IMPORT.csv YYYY-MM COMPANY_RUC OUTPUT_DIR",
);
const CTPDB02_USAGE: &str = concat!(
    "contable ctpdb02 SALES.csv ANNEXES.csv CTG.csv SALES_SUBJOURNALS.csv YYYY-MM COMPANY_RUC\n",
    "       contable ctpdb02 ordenar SALES.csv ANNEXES.csv CTG.csv SALES_SUBJOURNALS.csv YYYY-MM COMPANY_RUC\n",
    "       contable ctpdb02 consistencia SALES.csv ANNEXES.csv CTG.csv SALES_SUBJOURNALS.csv YYYY-MM COMPANY_RUC\n",
    "       contable ctpdb02 buscar SALES.csv ANNEXES.csv CTG.csv SALES_SUBJOURNALS.csv YYYY-MM COMPANY_RUC RUC_OR_ID\n",
    "       contable ctpdb02 soles SALES_REVIEW.csv",
);
const CTPDB04_USAGE: &str = "contable ctpdb04 RATES.csv YYYY-MM COMPANY_RUC\n       contable ctpdb04 exportar RATES.csv YYYY-MM COMPANY_RUC OUTPUT_DIR";
const CTREGC23_USAGE: &str =
    "contable ctregc23 ARCHIVE.csv YYYY-MM MN|US ORDER(1-6) [--format81 COLUMNS.csv]";
const CTREGC35_USAGE: &str = "contable ctregc35 ARCHIVE.csv YYYY-MM MN|US ORDER(1-5)";
const CTREGC10_USAGE: &str = "contable ctregc10 STATES JOURNAL ACCOUNTS ANNEXES COST_CENTERS PROJECT_START|- PROJECT_END|- CENTER_START|- CENTER_END|- MONTH_START(YYYY-MM) MONTH_END(YYYY-MM) ES|EN";
const CTGYP15B_USAGE: &str = "contable ctgyp15b PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS ANNEXES INITIAL_MONTH(YYYY-MM) MN|US DELEGATION [COST_CENTERS.csv|- DOCUMENT_TYPES.csv|-]";
const CTREGC36_USAGE: &str = "contable ctregc36 PRA_PURCHASES.csv YYYY-MM FORM_ORDER CONSTANCIA";
const CTREGC37_USAGE: &str = "contable ctregc37 PRA_CONTROL.csv YYYY-MM ACCOUNT";
const CTREGC34_USAGE: &str = "contable ctregc34 ARCHIVE.csv YYYY-MM MN|US ORDER(1-6)";
const CTREGC38_USAGE: &str =
    "contable ctregc38 JOURNAL.csv ACCOUNTS.csv AREAS.csv YYYY-MM MN|US AREA_FROM AREA_TO";
const CTREGC04_USAGE: &str = concat!(
    "contable ctregc04 preparar ARCHIVE.csv YYYY-MM MN|US\n",
    "       contable ctregc04 emitir ARCHIVE.csv USD_VALUES.csv YYYY-MM MN|US ORDER(1-6)",
);
const CTLIST14_USAGE: &str = "contable ctlist14 ARCHIVE.csv START_YYYY-MM END_YYYY-MM MN|US";
const CTREGC44_USAGE: &str = "contable ctregc44 ARCHIVE.csv YYYY-MM MN|US ORDER(1-6)";
const CTREGC45_USAGE: &str = concat!(
    "contable ctregc45 preparar ARCHIVE.csv YYYY-MM\n",
    "       contable ctregc45 emitir ARCHIVE.csv REINTEGRO.csv YYYY-MM MN|US",
);
const CTREGC28_USAGE: &str = concat!(
    "contable ctregc28 preparar ARCHIVE.csv YYYY-MM\n",
    "       contable ctregc28 emitir ARCHIVE.csv DUA_RECLASSIFICATION.csv YYYY-MM MN|US ORDER(1-6)",
);
const CTREGC22_USAGE: &str = concat!(
    "contable ctregc22 listar ARCHIVE.csv YYYY-MM MN|US\n",
    "       contable ctregc22 buscar ARCHIVE.csv YYYY-MM MN|US QUERY\n",
    "       contable ctregc22 consultar ARCHIVE.csv YYYY-MM MN|US VOUCHER_DATE SUBJOURNAL VOUCHER PROVIDER DOCUMENT_TYPE DOCUMENT_NUMBER\n",
    "       contable ctregc22 modificar ARCHIVE.csv YYYY-MM MN|US VOUCHER_DATE SUBJOURNAL VOUCHER PROVIDER DOCUMENT_TYPE DOCUMENT_NUMBER FIELD VALUE",
);
const CTCOMCO1_USAGE: &str =
    "contable ctcomco1 JOURNAL YYYY-MM proveedor|documento|fecha|subdiario";

fn emitir_daot_compras(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.get(2).is_some_and(|action| action == "buscar") {
        if args.len() != 6 {
            return Err(DAOT_COMPRAS_USAGE.into());
        }
        return contabilidad::daot_compras::buscar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        );
    }
    let annexes = match args.len() {
        16 => None,
        18 if args[16] == "--annexes" => Some(Path::new(&args[17])),
        _ => return Err(DAOT_COMPRAS_USAGE.into()),
    };
    let archives = args[4..16]
        .iter()
        .map(|path| Path::new(path).to_path_buf())
        .collect::<Vec<_>>();
    contabilidad::daot_compras::emitir_con_anexos(
        &args[2].to_string_lossy(),
        &args[3].to_string_lossy(),
        &archives,
        annexes,
        io::stdout().lock(),
    )
}

fn ejecutar_ctpdt01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 17 || args[2] != "consistencia" {
        return Err(CTPDT01_USAGE.into());
    }
    let archives = args[5..]
        .iter()
        .map(|path| Path::new(path).to_path_buf())
        .collect::<Vec<_>>();
    contabilidad::ctpdt01::consistencia(
        &args[3].to_string_lossy(),
        Path::new(&args[4]),
        &archives,
        io::stdout().lock(),
    )
}

fn ejecutar_ctpdt02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 17 || args[2] != "consistencia" {
        return Err(CTPDT02_USAGE.into());
    }
    let archives = args[5..]
        .iter()
        .map(|path| Path::new(path).to_path_buf())
        .collect::<Vec<_>>();
    contabilidad::ctpdt02::consistencia(
        &args[3].to_string_lossy(),
        Path::new(&args[4]),
        &archives,
        io::stdout().lock(),
    )
}

fn emitir_daot_ventas(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let annexes = match args.len() {
        16 => None,
        18 if args[16] == "--annexes" => Some(Path::new(&args[17])),
        _ => return Err(DAOT_VENTAS_USAGE.into()),
    };
    let archives = args[4..16]
        .iter()
        .map(|path| Path::new(path).to_path_buf())
        .collect::<Vec<_>>();
    contabilidad::daot_ventas::emitir(
        &args[2].to_string_lossy(),
        &args[3].to_string_lossy(),
        &archives,
        annexes,
        io::stdout().lock(),
    )
}

fn emitir_ctpd3550(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 16 {
        return Err(CTPD3550_USAGE.into());
    }
    let archives = args[4..]
        .iter()
        .map(|path| {
            if path == "-" {
                None
            } else {
                Some(Path::new(path).to_path_buf())
            }
        })
        .collect::<Vec<_>>();
    contabilidad::ctpd3550::emitir(
        &args[2].to_string_lossy(),
        &args[3].to_string_lossy(),
        &archives,
        io::stdout().lock(),
    )
}

fn ejecutar_ctregc22(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match args[2].to_string_lossy().as_ref() {
        "listar" if args.len() == 6 => contabilidad::ctregc22::listar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            io::stdout().lock(),
        ),
        "buscar" if args.len() == 7 => contabilidad::ctregc22::buscar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            io::stdout().lock(),
        ),
        "consultar" if args.len() == 12 => contabilidad::ctregc22::consultar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            &text(7),
            &text(8),
            &text(9),
            &text(10),
            &text(11),
            io::stdout().lock(),
        ),
        "modificar" if args.len() == 14 => contabilidad::ctregc22::modificar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            &text(7),
            &text(8),
            &text(9),
            &text(10),
            &text(11),
            &text(12),
            &text(13),
            io::stdout().lock(),
        ),
        _ => Err(CTREGC22_USAGE.into()),
    }
}

fn ejecutar_ctregc28(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 5) if command == "preparar" => {
            contabilidad::ctregc28::preparar(Path::new(&args[3]), &text(4), io::stdout().lock())
        }
        (Some(command), 8) if command == "emitir" => contabilidad::ctregc28::emitir(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &text(5),
            &text(6),
            &text(7),
            io::stdout().lock(),
        ),
        _ => Err(CTREGC28_USAGE.into()),
    }
}

fn ejecutar_ctregc45(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 5) if command == "preparar" => {
            contabilidad::ctregc45::preparar(Path::new(&args[3]), &text(4), io::stdout().lock())
        }
        (Some(command), 7) if command == "emitir" => contabilidad::ctregc45::emitir(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &text(5),
            &text(6),
            io::stdout().lock(),
        ),
        _ => Err(CTREGC45_USAGE.into()),
    }
}

fn ejecutar_ctregc04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 6) if command == "preparar" => contabilidad::ctregc04::preparar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            io::stdout().lock(),
        ),
        (Some(command), 8) if command == "emitir" => contabilidad::ctregc04::emitir(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &text(5),
            &text(6),
            &text(7),
            io::stdout().lock(),
        ),
        _ => Err(CTREGC04_USAGE.into()),
    }
}

fn ejecutar_ctlist14(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 6 {
        return Err(CTLIST14_USAGE.into());
    }
    contabilidad::ctlist14::emitir(
        Path::new(&args[2]),
        &args[3].to_string_lossy(),
        &args[4].to_string_lossy(),
        &args[5].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_cuentas_origen_destino(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::cuentas_origen_destino::emitir(
        Path::new(&args[2]),
        contabilidad::cuentas_origen_destino::Selection {
            currency: &args[3].to_string_lossy(),
            account_start: &args[4].to_string_lossy(),
            account_end: &args[5].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcost12(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 8 {
        return Err(CTCOST12_USAGE.into());
    }
    contabilidad::ctcost12::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        contabilidad::ctcost12::Selection {
            month: &args[4].to_string_lossy(),
            currency: &args[5].to_string_lossy(),
            account_start: &args[6].to_string_lossy(),
            account_end: &args[7].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

const CTCOST12_USAGE: &str =
    "contable ctcost12 JOURNAL ACCOUNTS YYYY-MM MN|US ACCOUNT_START ACCOUNT_END";

fn emitir_ratios(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let operation = args
        .get(2)
        .map(|value| value.to_string_lossy().into_owned());
    if operation.as_deref() == Some("emitir") && args.len() >= 12 {
        return emitir_ratios_workpaper(args);
    }
    let output = io::stdout().lock();
    match operation.as_deref() {
        Some("crear") if args.len() == 3 => contabilidad::ratios::crear(output),
        Some("listar") if args.len() == 4 => {
            contabilidad::ratios::listar(Path::new(&args[3]), output)
        }
        Some("consultar") if args.len() == 5 => contabilidad::ratios::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            output,
        ),
        Some("agregar") if args.len() == 9 => contabilidad::ratios::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            output,
        ),
        Some("modificar-item") if args.len() == 8 => contabilidad::ratios::modificar_item(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            output,
        ),
        Some("eliminar") if args.len() == 5 => contabilidad::ratios::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            output,
        ),
        Some("eliminar-item") if args.len() == 6 => contabilidad::ratios::eliminar_item(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            output,
        ),
        _ => Err("usage: contable ratios crear|listar|consultar|agregar|modificar-item|eliminar|eliminar-item|emitir ...".into()),
    }
}

fn emitir_ratios_workpaper(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 12 | 13) {
        return Err("ratio reference catalogs require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 12 | 13)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = match references {
        Some(13) => Some(Path::new(&args[12])),
        Some(12) => None,
        None if args.len() == 13 => Some(Path::new(&args[12])),
        None => None,
        _ => unreachable!(),
    };
    let annexes = references.map(|index| Path::new(&args[index + 1]));
    let document_types = references.map(|index| Path::new(&args[index + 2]));
    contabilidad::ratios::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        Path::new(&args[9]),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        io::stdout().lock(),
    )
}

fn emitir_elementos_costo(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::elementos_costo::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::elementos_costo::Selection {
            currency: &args[5].to_string_lossy(),
            account_start: &args[6].to_string_lossy(),
            account_end: &args[7].to_string_lossy(),
            page_break: &args[8].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_libro_mayor_bimoneda(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 10 | 11) {
        return Err("ledger reference catalogs require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 10 | 11)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = match references {
        Some(11) => Some(Path::new(&args[10])),
        Some(10) => None,
        None if args.len() == 11 => Some(Path::new(&args[10])),
        None => None,
        _ => unreachable!(),
    };
    let annexes = references.map(|index| Path::new(&args[index + 1]));
    let document_types = references.map(|index| Path::new(&args[index + 2]));
    let states = (args[4] != "-").then(|| Path::new(&args[4]));
    contabilidad::libro_mayor_bimoneda::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        states,
        cost_centers,
        annexes,
        document_types,
        contabilidad::libro_mayor_bimoneda::Selection {
            account_start: &args[5].to_string_lossy(),
            account_end: &args[6].to_string_lossy(),
            glosa: &args[7].to_string_lossy(),
            print_date: &args[8].to_string_lossy(),
            report_date: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_balance_comprobacion_nivel(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && matches!(args.len(), 14 | 15) {
        return Err("balance reference catalogs require --references".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = if references == Some(11) {
        None
    } else {
        optional_path(args, 11)
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::balance_comprobacion::emitir_por_nivel(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        cost_centers,
        annexes,
        document_types,
        false,
        io::stdout().lock(),
    )
}

fn emitir_ctbala02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 10 | 11 | 13 | 14) {
        return Err(format!("usage: {CTBALA02_USAGE}").into());
    }
    let references = args.iter().position(|argument| argument == "--references");
    if references.is_none() && !matches!(args.len(), 10 | 11) {
        return Err("balance reference catalogs require --references".into());
    }
    if references.is_some_and(|index| !matches!(index, 10 | 11)) {
        return Err("--references must follow the optional cost-center CSV".into());
    }
    if references.is_some_and(|index| args.len() != index + 3) {
        return Err("--references needs annex and document type CSV paths".into());
    }
    let cost_centers = match references {
        Some(11) => optional_path(args, 10),
        Some(10) => None,
        None if args.len() == 11 => optional_path(args, 10),
        None => None,
        _ => unreachable!(),
    };
    let annexes = references.and_then(|index| optional_path(args, index + 1));
    let document_types = references.and_then(|index| optional_path(args, index + 2));
    contabilidad::ctbala02::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        cost_centers,
        annexes,
        document_types,
        contabilidad::ctbala02::Selection {
            month: &args[7].to_string_lossy(),
            level: &args[8].to_string_lossy(),
            currency: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctbala08(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let (base_args, extended_company_name) = match args
        .iter()
        .position(|argument| argument == "--company-name")
    {
        Some(index) if index >= 13 && index + 2 == args.len() => (
            &args[..index],
            args[index + 1].to_string_lossy().into_owned(),
        ),
        Some(_) => return Err("--company-name needs a value as the final option".into()),
        None => (args, "-".to_owned()),
    };
    if !matches!(base_args.len(), 13 | 14 | 17) {
        return Err("invalid CTBALA08 arguments".into());
    }
    let cost_centers = (base_args.len() >= 14)
        .then(|| optional_path(base_args, 13))
        .flatten();
    let (annexes, document_types) = if base_args.len() == 17 {
        if base_args[14] != "--references" {
            return Err("CTBALA08 reference catalogs must follow --references".into());
        }
        (optional_path(base_args, 15), optional_path(base_args, 16))
    } else {
        (None, None)
    };
    contabilidad::ctbala08::emitir(
        Path::new(&base_args[2]),
        Path::new(&base_args[3]),
        Path::new(&base_args[4]),
        Path::new(&base_args[5]),
        Path::new(&base_args[6]),
        cost_centers,
        annexes,
        document_types,
        contabilidad::ctbala08::Selection {
            month: &base_args[7].to_string_lossy(),
            account_start: &base_args[8].to_string_lossy(),
            account_end: &base_args[9].to_string_lossy(),
            currency: &base_args[10].to_string_lossy(),
            subtotal: &base_args[11].to_string_lossy(),
            spacing: &base_args[12].to_string_lossy(),
            extended_company_name: &extended_company_name,
        },
        io::stdout().lock(),
    )
}

fn emitir_ctbaex08(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 12 | 13 | 16) {
        return Err("invalid CTBAEX08 arguments".into());
    }
    let cost_centers = (args.len() >= 13)
        .then(|| optional_path(args, 12))
        .flatten();
    let (annexes, document_types) = if args.len() == 16 {
        if args[13] != "--references" {
            return Err("CTBAEX08 reference catalogs must follow --references".into());
        }
        (optional_path(args, 14), optional_path(args, 15))
    } else {
        (None, None)
    };
    contabilidad::ctbaex08::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        cost_centers,
        annexes,
        document_types,
        contabilidad::ctbaex08::Selection {
            month: &args[8].to_string_lossy(),
            currency: &args[9].to_string_lossy(),
            consider_net_month: &args[10].to_string_lossy(),
            spacing: &args[11].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn explorar_ctbala08(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 12 | 13 | 16) {
        return Err("invalid CTBALA08 explore arguments".into());
    }
    let cost_centers = (args.len() >= 13)
        .then(|| optional_path(args, 12))
        .flatten();
    let (annexes, document_types) = if args.len() == 16 {
        if args[13] != "--references" {
            return Err("CTBALA08 reference catalogs must follow --references".into());
        }
        (optional_path(args, 14), optional_path(args, 15))
    } else {
        (None, None)
    };
    let max_levels = args[11]
        .to_string_lossy()
        .parse::<usize>()
        .map_err(|_| "max levels must be from 1 to 6")?;
    contabilidad::ctbala08::explorar(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        cost_centers,
        annexes,
        document_types,
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        max_levels,
        io::stdout().lock(),
    )
}

fn consultar_ctbala08(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 10 | 11 | 14) {
        return Err("invalid CTBALA08 query arguments".into());
    }
    let cost_centers = (args.len() >= 11)
        .then(|| optional_path(args, 10))
        .flatten();
    let (annexes, document_types) = if args.len() == 14 {
        if args[11] != "--references" {
            return Err("CTBALA08 reference catalogs must follow --references".into());
        }
        (optional_path(args, 12), optional_path(args, 13))
    } else {
        (None, None)
    };
    contabilidad::ctbala08::consultar(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        cost_centers,
        annexes,
        document_types,
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        io::stdin().lock(),
        io::stdout().lock(),
        io::stderr().lock(),
    )
}

fn emitir_ctbala08_movimientos(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if !matches!(args.len(), 11 | 12 | 15) {
        return Err("invalid CTBALA08 movement arguments".into());
    }
    let cost_centers = (args.len() >= 12)
        .then(|| optional_path(args, 11))
        .flatten();
    let (annexes, document_types) = if args.len() == 15 {
        if args[12] != "--references" {
            return Err("CTBALA08 reference catalogs must follow --references".into());
        }
        (optional_path(args, 13), optional_path(args, 14))
    } else {
        (None, None)
    };
    contabilidad::ctbala08::movimientos(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        cost_centers,
        annexes,
        document_types,
        &args[8].to_string_lossy(),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctcobr80(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctcobr80::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::ctcobr80::Selection {
            month: &args[5].to_string_lossy(),
            account_start: &args[6].to_string_lossy(),
            account_end: &args[7].to_string_lossy(),
            currency: &args[8].to_string_lossy(),
            subtotal: &args[9].to_string_lossy(),
            spacing: &args[10].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctbala07(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if !(8..=15).contains(&args.len()) {
        return Err("ctbala07 needs journal, accounts, states, month, currency, mode, and optional report flags".into());
    }
    let mode = match args[7].to_str() {
        Some("mensual") => contabilidad::ctbala07::Mode::Mensual,
        Some("acumulado") => contabilidad::ctbala07::Mode::Acumulado,
        _ => return Err("ctbala07 mode must be mensual or acumulado".into()),
    };
    let mut result_format = String::from("naturaleza");
    let mut result_format_seen = false;
    let mut include_order_accounts = false;
    let mut include_order_accounts_seen = false;
    let mut balances = None;
    let mut balances_seen = false;
    let mut general_tables = None;
    let mut general_tables_seen = false;
    let mut index = 8;
    while index < args.len() {
        match args[index].to_string_lossy().as_ref() {
            "--incluir-cuentas-orden" if !include_order_accounts_seen => {
                include_order_accounts = true;
                include_order_accounts_seen = true;
                index += 1;
            }
            "--resultado" if !result_format_seen && index + 1 < args.len() => {
                result_format = args[index + 1].to_string_lossy().into_owned();
                if !matches!(result_format.as_str(), "funcion" | "naturaleza") {
                    return Err("--resultado must be funcion or naturaleza".into());
                }
                result_format_seen = true;
                index += 2;
            }
            "--resultado" => {
                return Err("--resultado needs funcion or naturaleza and may appear once".into());
            }
            "--balances" if !balances_seen && index + 1 < args.len() => {
                balances = Some(Path::new(&args[index + 1]));
                balances_seen = true;
                index += 2;
            }
            "--balances" => {
                return Err("--balances needs a CTBALH CSV path and may appear once".into());
            }
            "--tables" if !general_tables_seen && index + 1 < args.len() => {
                general_tables = Some(Path::new(&args[index + 1]));
                general_tables_seen = true;
                index += 2;
            }
            "--tables" => {
                return Err("--tables needs a CTTABL CSV path and may appear once".into());
            }
            "--incluir-cuentas-orden" => {
                return Err("--incluir-cuentas-orden may appear only once".into());
            }
            option => return Err(format!("unsupported ctbala07 option {option}").into()),
        }
    }
    if balances.is_some() != general_tables.is_some() {
        return Err("CTBALH input requires both --balances and --tables".into());
    }
    if result_format_seen && balances.is_none() {
        return Err("--resultado requires both --balances and --tables".into());
    }
    contabilidad::ctbala07::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        mode,
        &result_format,
        include_order_accounts,
        balances,
        general_tables,
        io::stdout().lock(),
    )
}

fn emitir_ctbala35(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctbala35::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        optional_path(args, 16),
        optional_path(args, 17),
        optional_path(args, 18),
        contabilidad::ctbala35::Selection {
            month: &args[7].to_string_lossy(),
            currency: &args[8].to_string_lossy(),
            annex_limit: &args[9].to_string_lossy(),
            include_documents: &args[10].to_string_lossy(),
            include_opening: &args[11].to_string_lossy(),
            print_system_date: &args[12].to_string_lossy(),
            company_name: &args[13].to_string_lossy(),
            extended_company_name: &args[14].to_string_lossy(),
            use_extended_company_name: &args[15].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_documentos_pendientes(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() == 13 && args[12] != "--cancelados" {
        return Err("the only supported option is --cancelados".into());
    }
    let cutoff = args[6].to_string_lossy();
    let account_start = args[7].to_string_lossy();
    let account_end = args[8].to_string_lossy();
    let cost_centers = optional_path(args, 9);
    let annexes = Path::new(&args[10]);
    let document_types = Path::new(&args[11]);
    let filters = contabilidad::documentos_pendientes::Filters {
        account_start: account_start.as_ref(),
        account_end: account_end.as_ref(),
    };
    if args[2] == "pendientes" {
        contabilidad::documentos_pendientes::pendientes(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            cutoff.as_ref(),
            filters,
            cost_centers,
            Some(annexes),
            Some(document_types),
            args.len() == 13,
            io::stdout().lock(),
        )
    } else {
        if args.len() == 13 {
            return Err("--cancelados is only valid for the pending-document report".into());
        }
        contabilidad::documentos_pendientes::saldo_anexo(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            cutoff.as_ref(),
            filters,
            cost_centers,
            Some(annexes),
            Some(document_types),
            io::stdout().lock(),
        )
    }
}

fn emitir_ctdocu02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let document_selection = match args[8].to_str() {
        Some("pendientes-contable") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::PendingAccounting
        }
        Some("pendientes-regularizar") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::PendingForRegularization
        }
        Some("pendientes") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::Pending
        }
        Some("pendientes-y-cancelados") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::PendingAndCancelled
        }
        _ => return Err("invalid CTDOCU02 document selection".into()),
    };
    let include_reference_annex = match args[9].to_str() {
        Some("S") => true,
        Some("N") => false,
        _ => return Err("CTDOCU02 reference-annex option must be S or N".into()),
    };
    contabilidad::documentos_pendientes::ctdocu02::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        optional_path(args, 10),
        Some(Path::new(&args[11])),
        Some(Path::new(&args[12])),
        contabilidad::documentos_pendientes::ctdocu02::Selection {
            report_code: "CTDOCU02",
            cutoff_date: &args[5].to_string_lossy(),
            account_start: &args[6].to_string_lossy(),
            account_end: &args[7].to_string_lossy(),
            document_selection,
            include_reference_annex,
            annex_type_filter: None,
            annex_start: "-",
            annex_end: "-",
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdocu03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let document_selection = match args[8].to_str() {
        Some("pendientes-contable") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::PendingAccounting
        }
        Some("pendientes-regularizar") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::PendingForRegularization
        }
        Some("pendientes") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::Pending
        }
        Some("pendientes-y-cancelados") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::PendingAndCancelled
        }
        _ => return Err("invalid CTDOCU03 document selection".into()),
    };
    contabilidad::documentos_pendientes::ctdocu03::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        optional_path(args, 12),
        Some(Path::new(&args[13])),
        Some(Path::new(&args[14])),
        contabilidad::documentos_pendientes::ctdocu03::Selection {
            cutoff_date: &args[5].to_string_lossy(),
            account_start: &args[6].to_string_lossy(),
            account_end: &args[7].to_string_lossy(),
            document_selection,
            annex_type: &args[9].to_string_lossy(),
            annex_start: &args[10].to_string_lossy(),
            annex_end: &args[11].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdocu04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdocu04::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        optional_path(args, 4),
        optional_path(args, 5),
        optional_path(args, 6),
        optional_path(args, 7),
        contabilidad::ctdocu04::Selection {
            date_start: &args[8].to_string_lossy(),
            date_end: &args[9].to_string_lossy(),
            account_start: &args[10].to_string_lossy(),
            account_end: &args[11].to_string_lossy(),
            account_mode: &args[12].to_string_lossy(),
            glosa_mode: &args[13].to_string_lossy(),
            print_datetime: &args[14].to_string_lossy(),
            large_format: &args[15].to_string_lossy(),
            annex_start: &args[16].to_string_lossy(),
            annex_end: &args[17].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdocu10(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdocu10::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::ctdocu10::Selection {
            level: &args[5].to_string_lossy(),
            account_start: &args[6].to_string_lossy(),
            account_end: &args[7].to_string_lossy(),
            page_by_account: &args[8].to_string_lossy(),
            print_datetime: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn consultar_ctdocu19(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdocu19::consultar(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn listar_ctdocu19(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdocu19::listar(
        Path::new(&args[3]),
        Path::new(&args[4]),
        io::stdout().lock(),
    )
}

fn listar_saldos_ctdocu19(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdocu19::listar_saldos(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        &args[6].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctdocu01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdocu01::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        &args[7].to_string_lossy(),
        io::stdout().lock(),
    )
}

fn emitir_ctdocu09(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdocu09::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::ctdocu09::Selection {
            currency: &args[5].to_string_lossy(),
            level: &args[6].to_string_lossy(),
            account_start: &args[7].to_string_lossy(),
            account_end: &args[8].to_string_lossy(),
            page_by_account: &args[9].to_string_lossy(),
            print_datetime: &args[10].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdocu18(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdocu18::emitir(
        optional_path(args, 2),
        Path::new(&args[3]),
        Path::new(&args[4]),
        optional_path(args, 5),
        contabilidad::ctdocu18::Selection {
            balance_level: &args[6].to_string_lossy(),
            account_start: &args[7].to_string_lossy(),
            account_end: &args[8].to_string_lossy(),
            date_start: &args[9].to_string_lossy(),
            date_end: &args[10].to_string_lossy(),
            glosa_mode: &args[11].to_string_lossy(),
            form: &args[12].to_string_lossy(),
            page_by_account: &args[13].to_string_lossy(),
            print_datetime: &args[14].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdocu21(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdocu21::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        contabilidad::ctdocu21::Selection {
            account: &args[6].to_string_lossy(),
            annex_selected: &args[7].to_string_lossy(),
            annex_start: &args[8].to_string_lossy(),
            annex_end: &args[9].to_string_lossy(),
            date_start: &args[10].to_string_lossy(),
            date_end: &args[11].to_string_lossy(),
            glosa_mode: &args[12].to_string_lossy(),
            print_datetime: &args[13].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdocu26(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctdocu26::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        optional_path(args, 4),
        optional_path(args, 5),
        contabilidad::ctdocu26::Selection {
            project_dimension: &args[6].to_string_lossy(),
            date_start: &args[7].to_string_lossy(),
            date_end: &args[8].to_string_lossy(),
            currency: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcuen01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctcuen01::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        contabilidad::ctcuen01::Selection {
            year: &args[4].to_string_lossy(),
            currency: &args[5].to_string_lossy(),
            account_start: &args[6].to_string_lossy(),
            account_end: &args[7].to_string_lossy(),
            month_start: &args[8].to_string_lossy(),
            month_end: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcuen04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctcuen04::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        contabilidad::ctcuen04::Selection {
            currency: &args[4].to_string_lossy(),
            account_start: &args[5].to_string_lossy(),
            account_end: &args[6].to_string_lossy(),
            month_start: &args[7].to_string_lossy(),
            month_end: &args[8].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctcuen02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctcuen02::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        contabilidad::ctcuen02::Selection {
            year: &args[4].to_string_lossy(),
            currency: &args[5].to_string_lossy(),
            account: &args[6].to_string_lossy(),
            month_start: &args[7].to_string_lossy(),
            month_end: &args[8].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctdocu16(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let document_selection = match args[8].to_str() {
        Some("pendientes-contable") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::PendingAccounting
        }
        Some("pendientes-regularizar") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::PendingForRegularization
        }
        Some("pendientes") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::Pending
        }
        Some("pendientes-y-cancelados") => {
            contabilidad::documentos_pendientes::ctdocu02::DocumentSelection::PendingAndCancelled
        }
        _ => return Err("invalid CTDOCU16 document selection".into()),
    };
    contabilidad::documentos_pendientes::ctdocu16::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        optional_path(args, 9),
        Some(Path::new(&args[10])),
        Some(Path::new(&args[11])),
        contabilidad::documentos_pendientes::ctdocu16::Selection {
            cutoff_date: &args[5].to_string_lossy(),
            account_start: &args[6].to_string_lossy(),
            account_end: &args[7].to_string_lossy(),
            document_selection,
        },
        io::stdout().lock(),
    )
}

fn emitir_documentos_antiguedad(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let sort_by_name = match args[15].to_str() {
        Some("nombre") => true,
        Some("cuenta") => false,
        _ => return Err("sort order must be nombre or cuenta".into()),
    };
    let include_annex_summary = match args[16].to_str() {
        Some("resumen") => true,
        Some("detalle") => false,
        _ => return Err("summary option must be resumen or detalle".into()),
    };
    contabilidad::documentos_pendientes::antiguedad(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        &args[13].to_string_lossy(),
        &args[14].to_string_lossy(),
        sort_by_name,
        include_annex_summary,
        optional_path(args, 17),
        io::stdout().lock(),
    )
}

fn emitir_ctvenc02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let scope = args
        .get(17)
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "vencidos".to_owned());
    let upcoming_day_ranges = args
        .get(18)
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "-".to_owned());
    contabilidad::documentos_pendientes::ctvenc02::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        optional_path(args, 16),
        contabilidad::documentos_pendientes::ctvenc02::Selection {
            as_of_date: &args[8].to_string_lossy(),
            currency: &args[9].to_string_lossy(),
            period: &args[10].to_string_lossy(),
            display: &args[11].to_string_lossy(),
            group_by: &args[12].to_string_lossy(),
            annex_start: &args[13].to_string_lossy(),
            annex_end: &args[14].to_string_lossy(),
            day_ranges: &args[15].to_string_lossy(),
            scope: &scope,
            upcoming_day_ranges: &upcoming_day_ranges,
        },
        io::stdout().lock(),
    )
}

fn emitir_documentos_por_vencimiento(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::documentos_pendientes::por_vencimiento(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        &args[9].to_string_lossy(),
        &args[10].to_string_lossy(),
        &args[11].to_string_lossy(),
        &args[12].to_string_lossy(),
        &args[13].to_string_lossy(),
        &args[14].to_string_lossy(),
        &args[15].to_string_lossy(),
        optional_path(args, 16),
        io::stdout().lock(),
    )
}

const CARGA_INICIAL_USAGE: &str = "contable conciliacion carga-inicial listar ENTRIES [QUERY] | contable conciliacion carga-inicial agregar|modificar ENTRIES BANK_ACCOUNTS DOCUMENT_TYPES BANK DATE VOUCHER SEQUENCE DOCUMENT_TYPE DOCUMENT_NUMBER DOCUMENT_DATE DESCRIPTION AMOUNT | contable conciliacion carga-inicial eliminar ENTRIES BANK VOUCHER SEQUENCE";
const MOVIMIENTOS_CONTABLES_USAGE: &str = "contable conciliacion movimientos corregir MOVEMENTS DOCUMENT_TYPES BANK YYYY-MM DATE SUBJOURNAL VOUCHER SEQUENCE DOCUMENT_TYPE|- DOCUMENT_NUMBER|- DOCUMENT_DATE|- | contable conciliacion movimientos eliminar MOVEMENTS YYYY-MM";
const ESTADOS_CUENTA_USAGE: &str = "contable conciliacion estados agregar|modificar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK NUMBER START_DATE END_DATE BALANCE_DATE CHARGES|- CREDITS|- OPENING_BALANCE|- | contable conciliacion estados eliminar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK NUMBER | contable conciliacion estados consultar BANK_ACCOUNTS STATEMENTS BANK NUMBER | contable conciliacion estados buscar BANK_ACCOUNTS STATEMENTS QUERY";
const ESTADOS_RELACION_USAGE: &str = "contable conciliacion estados relacion BANK_ACCOUNTS STATEMENTS numero|banco RANGE_START RANGE_END DATE_START DATE_END MN|US|-";
const ESTADOS_IMPRIMIR_USAGE: &str = "contable conciliacion estados imprimir BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS numero|banco RANGE_START RANGE_END DATE_START DATE_END";
const ESTADOS_MOVIMIENTOS_USAGE: &str = "contable conciliacion estados movimientos agregar|modificar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT ITEM DATE REFERENCE DOCUMENT_TYPE DOCUMENT_NUMBER AMOUNT | contable conciliacion estados movimientos situacion BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT ITEM P|R | contable conciliacion estados movimientos eliminar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS BANK STATEMENT ITEM";
const COMPROBANTES_SITUACION_USAGE: &str =
    "contable comprobantes situacion STATES JOURNAL YYYY MM [SUBJOURNAL VOUCHER]";
const CTMOVI03_EXPORTAR_ADJUNTOS_USAGE: &str =
    "contable ctmovi03 exportar-adjuntos XML|PDF SELECTION.csv CTTABL.csv OUT_DIR";
const CTANEX03_USAGE: &str = "contable ctanex03 agregar ANNEXES.csv ANNEX_TYPES.csv ENTRY.csv";
const CTMOVI03_CONSULTA_SQL_USAGE: &str = "contable ctmovi03 consulta-sql CTCOMC.csv CTTABL.csv CPCARX.csv UTFREC.csv YYYY|0000 MM todos|pendiente|finalizado TYPE|- NUMBER_CONTAINS|-";
const CTMOVI90_USAGE: &str = "contable ctmovi90 JOURNAL ACCOUNTS YYYY-MM";
const COMPROBANTES_COPIAR_USAGE: &str = "contable comprobantes copiar JOURNAL SUBJOURNAL VOUCHER SOURCE_DATE NEW_DATE [VOUCHER_DESCRIPTION] [--states STATES.csv]";
const CTCOPI07_USAGE: &str =
    "contable ctcopi07 JOURNAL SUBJOURNAL VOUCHER SOURCE_DATE NEW_DATE [VOUCHER_DESCRIPTION]";
const CTCOPI07_STATE_USAGE: &str = "contable ctcopi07 con-estado JOURNAL STATES SUBJOURNAL VOUCHER SOURCE_DATE NEW_DATE [VOUCHER_DESCRIPTION]";
const CTCOPI07_CONVERSION_USAGE: &str = "contable ctcopi07 copiar-conversion JOURNAL SUBJOURNAL VOUCHER SOURCE_DATE NEW_DATE MN|US M|V RATES.csv [VOUCHER_DESCRIPTION] | contable ctcopi07 copiar-conversion JOURNAL SUBJOURNAL VOUCHER SOURCE_DATE NEW_DATE MN|US F RATE_DATE buy|sell RATES.csv [VOUCHER_DESCRIPTION] | contable ctcopi07 copiar-conversion JOURNAL SUBJOURNAL VOUCHER SOURCE_DATE NEW_DATE MN|US C RATE [VOUCHER_DESCRIPTION]";
const CTCOPI07_REPLACE_USAGE: &str = "contable ctcopi07 reemplazar TEMPLATE.csv CHANGES.csv";
const CTCOPI07_SOURCES_USAGE: &str =
    "contable ctcopi07 fuentes JOURNAL NEW_DATE [--ejercicio-anterior]";
const PLAN_CUENTAS_SUNAT_USAGE: &str = "contable plan-cuentas-sunat inicializar|importar|listar|ordenar|buscar|consultar|agregar|modificar|eliminar ...";
const PLAN_CUENTAS_SUNAT_ASSIGNMENTS_USAGE: &str =
    "contable plan-cuentas-sunat asignaciones inicializar|asignar|listar|eliminar ...";
const PLAN_CUENTAS_SUNAT_ASSIGN_USAGE: &str = "contable plan-cuentas-sunat asignaciones asignar COMPANY_ACCOUNTS SUNAT_ACCOUNTS ASSIGNMENTS COMPANY_CODE SUNAT_CODE";
const PLAN_CUENTAS_SUNAT_LIST_ASSIGNMENTS_USAGE: &str =
    "contable plan-cuentas-sunat asignaciones listar COMPANY_ACCOUNTS SUNAT_ACCOUNTS ASSIGNMENTS";
const PLAN_CUENTAS_SUNAT_DELETE_ASSIGNMENT_USAGE: &str =
    "contable plan-cuentas-sunat asignaciones eliminar ASSIGNMENTS COMPANY_CODE";
const PLAN_CUENTAS_SUNAT_PENDING_USAGE: &str = "contable plan-cuentas-sunat pendientes PERIODS STATES JOURNAL COMPANY_ACCOUNTS RATES SUNAT_ACCOUNTS ASSIGNMENTS YYYY COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|-";
const PLAN_CUENTAS_SUNAT_PREVIEW_USAGE: &str = "contable plan-cuentas-sunat previo PERIODS STATES JOURNAL COMPANY_ACCOUNTS RATES SUNAT_ACCOUNTS ASSIGNMENTS YYYY COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|-";
const DOCUMENTOS_ANTIGUEDAD_USAGE: &str = "contable documentos antiguedad STATES JOURNAL ACCOUNTS TABLE94 ANNEXES DOCUMENT_TYPES CUTOFF cobrar|pagar MN|US vencidos|por-vencer|ambos ANNEX_START ANNEX_END nombre|cuenta resumen|detalle [COST_CENTERS|-]";
const DOCUMENTOS_VENCIMIENTO_USAGE: &str = "contable documentos por-vencimiento STATES JOURNAL ACCOUNTS TABLE94 ANNEXES DOCUMENT_TYPES AS_OF cobrar|pagar ANNEX_TYPE|- ANNEX_START ANNEX_END DUE_DATE_START DUE_DATE_END [COST_CENTERS|-]";
const CTVENC02_USAGE: &str = "contable ctvenc02 STATES JOURNAL ACCOUNTS TABLE94 ANNEXES DOCUMENT_TYPES AS_OF MN|US mensual|trimestral|anual detalle|resumen cliente|cuenta|cuenta-cliente ANNEX_START ANNEX_END DAYS|- [COST_CENTERS|- [SCOPE(vencidos|por-vencer|ambos) UPCOMING_DAYS|-]]";
const CTDOCU02_USAGE: &str = "contable ctdocu02 STATES JOURNAL ACCOUNTS AS_OF ACCOUNT_START ACCOUNT_END pendientes-contable|pendientes-regularizar|pendientes|pendientes-y-cancelados S|N COST_CENTERS|- ANNEXES DOCUMENT_TYPES";
const CTDOCU03_USAGE: &str = "contable ctdocu03 STATES JOURNAL ACCOUNTS AS_OF ACCOUNT_START ACCOUNT_END pendientes-contable|pendientes-regularizar|pendientes|pendientes-y-cancelados ANNEX_TYPE ANNEX_START ANNEX_END COST_CENTERS|- ANNEXES DOCUMENT_TYPES";
const CTDOCU16_USAGE: &str = "contable ctdocu16 STATES JOURNAL ACCOUNTS AS_OF ACCOUNT_START ACCOUNT_END pendientes-contable|pendientes-regularizar|pendientes|pendientes-y-cancelados COST_CENTERS|- ANNEXES DOCUMENT_TYPES";
const CTDOCU04_USAGE: &str = "contable ctdocu04 JOURNAL ACCOUNTS STATES|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- DATE_START DATE_END ACCOUNT_START ACCOUNT_END cuenta|cuenta-anexo principal|movimientos|ambas S|N S|N ANNEX_START ANNEX_END";
const CTDOCU10_USAGE: &str =
    "contable ctdocu10 CTANAR ACCOUNTS ANNEXES 2|3 ACCOUNT_START ACCOUNT_END S|N S|N";
const CTDOCU19_USAGE: &str = "contable ctdocu19 listar ANNEXES ANNEX_TYPES | contable ctdocu19 saldos CTANAR ACCOUNTS ANNEXES codigo|descripcion | contable ctdocu19 CTANAR ACCOUNTS ANNEXES ANNEX_TYPE ANNEX_CODE";
const CTDOCU01_USAGE: &str =
    "contable ctdocu01 STATES JOURNAL ACCOUNTS ANNEXES DOCUMENT_TYPES AS_OF_DATE";
const CTDOCU09_USAGE: &str =
    "contable ctdocu09 CTANAR ACCOUNTS ANNEXES MN|US 2|3 ACCOUNT_START ACCOUNT_END S|N S|N";
const CTANAC01_USAGE: &str = "contable ctanac01 STATES JOURNAL ACCOUNTS ANNEXES DOCUMENT_TYPES DOC_TYPE_START DOC_NUMBER_START DOC_TYPE_END DOC_NUMBER_END ACCOUNT_START ACCOUNT_END ANNEX_START|- ANNEX_END|- DATE_START DATE_END principal|movimiento S|N S|N";
const CTDOCU05_USAGE: &str = "contable ctdocu05 STATES JOURNAL ACCOUNTS ANNEXES MN|US ANNEX_TYPE ANNEX_START|- ANNEX_END|- DATE_START DATE_END principal|movimiento";
const CTDOCU08_USAGE: &str = "contable ctdocu08 STATES JOURNAL ACCOUNTS TABLE94 ANNEXES DOCUMENT_TYPES AS_OF cobrar|pagar ANNEX_TYPE|- ANNEX_START ANNEX_END DUE_DATE_START DUE_DATE_END [COST_CENTERS|-]";
const CTANAC02_USAGE: &str = "contable ctanac02 STATES JOURNAL ACCOUNTS ANNEXES COST_CENTERS GENERAL_TABLES ANNEX_TYPE ANNEX_CODE COST_TITLE_CODE COST_START COST_END ACCOUNT_START ACCOUNT_END DATE_START DATE_END principal|movimiento";
const CTANAC04_USAGE: &str = "contable ctanac04 CTANAR ACCOUNTS ANNEXES ANNEX_TYPE ANNEX_START ANNEX_END ACCOUNT_START ACCOUNT_END MN|US|BIM";
const CTANAC05_USAGE: &str = "contable ctanac05 STATES JOURNAL ACCOUNTS ANNEXES ANNEX_TYPE ANNEX_START|- ANNEX_END|- DATE_START DATE_END principal|movimiento";
const CTANAC06_USAGE: &str = "contable ctanac06 STATES JOURNAL ACCOUNTS ANNEXES ANNEX_START ANNEX_END DATE_START DATE_END principal|movimiento";
const CTANRE02_USAGE: &str = "contable ctanre02 STATES JOURNAL ACCOUNTS ANNEXES COST_CENTERS ANNEX_TYPE ANNEX_START|- ANNEX_END|- CENTER_START|- CENTER_END|- ACCOUNT_START|- ACCOUNT_END|- DATE_START DATE_END MN|US anual|acumulado";
const CTANRE01_USAGE: &str = "contable ctanre01 STATES JOURNAL ACCOUNTS ANNEXES REFERENCE_ANNEX_TYPE ANNEX_START ANNEX_END DATE_START DATE_END ACCOUNT_START ACCOUNT_END";
const CTANRE03_USAGE: &str = "contable ctanre03 STATES JOURNAL ACCOUNTS ANNEXES REFERENCE_ANNEX_TYPE ANNEX_START ANNEX_END DATE_START DATE_END ACCOUNT_START ACCOUNT_END principal|movimiento";
const CTDOCU18_USAGE: &str = "contable ctdocu18 STATES|- JOURNAL ACCOUNTS COST_CENTERS|- 2|3 ACCOUNT_START ACCOUNT_END DATE_START DATE_END principal|movimiento chico|grande S|N S|N";
const CTDOCU21_USAGE: &str = "contable ctdocu21 STATES JOURNAL ACCOUNTS ANNEXES ACCOUNT S|N ANNEX_START|- ANNEX_END|- DATE_START DATE_END principal|movimiento|ambas S|N";
const CTDOCU26_USAGE: &str = "contable ctdocu26 JOURNAL ACCOUNTS ANNEXES|- COST_CENTERS|- anexo|referencia DATE_START DATE_END MN|US";
const CTCUEN01_USAGE: &str =
    "contable ctcuen01 JOURNAL ACCOUNTS YEAR MN|US ACCOUNT_START ACCOUNT_END MONTH_START MONTH_END";
const CTCUEN04_USAGE: &str =
    "contable ctcuen04 JOURNAL ACCOUNTS MN|US ACCOUNT_START ACCOUNT_END MONTH_START MONTH_END";
const CTVARI06_USAGE: &str = "contable ctvari06 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM SUBJOURNAL|XX MN|US [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-]";
const CTBALA04_USAGE: &str = "contable ctbala04 PERIODS ACCOUNTS FORMATS BALANCES YYYY-MM MN|US [10|20 S|N S|N dos-columnas|continuo S|N es|en]";
const CTBALA10_USAGE: &str = "contable ctbala10 JOURNAL ACCOUNTS MN|US ACCOUNT_START ACCOUNT_END YYYY-MM_START YYYY-MM_END 0|2|3|4 S|N vertical|horizontal 1|2 TITLE";
const CTBALA27_USAGE: &str = contabilidad::ctbala27::USAGE;
const CTBALA14_USAGE: &str = "contable ctbala14 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US [10|20] S|N [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";
const CTBALA16_USAGE: &str = "contable ctbala16 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20 S|M 80|132 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";
const CTBALA34_USAGE: &str = "contable ctbala34 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";
const CTBALA40_USAGE: &str = "contable ctbala40 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20 [S|M] 80|132 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";
const CTBALA18_USAGE: &str = "contable ctbala18 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";
const CTBALA08_USAGE: &str = "contable ctbala08 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START|- ACCOUNT_END|- MN|US none|2|3|2+3|4 1|2 [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-] [--company-name NAME]";
const CTDOCU11_USAGE: &str = "contable ctdocu11 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START|- ACCOUNT_END|- MN|US none|2|3|2+3|4 1|2 [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-] [--company-name NAME]";
const CTBALA08_CONSULTA_USAGE: &str = "contable ctbala08 consulta PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM MN|US [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-] < account-selections.txt";
const CTBALA08_EXPLORAR_USAGE: &str = "contable ctbala08 explorar PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM MN|US ROOT_ACCOUNT|- MAX_LEVELS(1-6) [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-]";
const CTBALA08_MOVIMIENTOS_USAGE: &str = "contable ctbala08 movimientos PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM MN|US ACCOUNT [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-]";
const CTBAEX08_USAGE: &str = "contable ctbaex08 PERIODS STATES JOURNAL ACCOUNTS RATES EXTERNAL_ACCOUNTS YYYY-MM MN|US S|N 1|2 [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-]";
const CTBALA02_USAGE: &str = "contable ctbala02 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM 2|3|4 MN|US [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-]";
const CTCOBR80_USAGE: &str = "contable ctcobr80 CTANAR.csv ACCOUNTS.csv ANNEXES.csv YYYY-MM ACCOUNT_START|- ACCOUNT_END|- MN|US none|2|3|2+3|4 1|2";
const CTBALA35_USAGE: &str = "contable ctbala35 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM MN|US ANNEX_LIMIT INCLUDE_DOCUMENTS(S|N) OPENING_AMOUNTS(S|N) PRINT_DATE(S|N) COMPANY EXTENDED_COMPANY|- EXTENDED(S|N) COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|-";
const CTGRAF01_USAGE: &str = "contable ctgraf01 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS SELECTIONS YYYY-MM_START YYYY-MM_END MN|US balance|function|nature account|rubric annual|monthly|daily bar-3d|bar-2d|line-3d|line-2d|area-3d|area-2d|step-3d|step-2d|combination-3d|combination-2d|pie-2d|xy-2d|line|bar|pie TITLE X_TITLE Y_TITLE none|thousands [COST_CENTERS|-] [ANNEXES|-] [DOCUMENT_TYPES|-]";
const CTPRES11_USAGE: &str = "contable ctpres11 inicializar | exportar BUDGET.csv | listar BUDGET.csv [YYYY-MM|-] [CENTER|XXXXXX|-] [ACCOUNT|-] | agregar|modificar BUDGET.csv ACCOUNTS.csv COST_CENTERS.csv YYYY-MM CENTER|XXXXXX ACCOUNT AMOUNT | eliminar BUDGET.csv YYYY-MM CENTER|XXXXXX ACCOUNT | importar BUDGET.csv INPUT.csv ACCOUNTS.csv COST_CENTERS.csv overwrite|new-only";
const CTFACT_USAGE: &str = "contable ctfact|ctfact01 crear | importar CTFACT.csv | listar INDEXES.csv | consultar INDEXES.csv YEAR | agregar INDEXES.csv ENTRY.csv | modificar INDEXES.csv YEAR ENTRY.csv | eliminar INDEXES.csv YEAR";
const CTAJU01_USAGE: &str = "contable ctaju01 crear | importar CAJ01.csv ACCOUNTS.csv | listar ADJUSTMENTS.csv | consultar ADJUSTMENTS.csv B|N|F ACCOUNT_TO_ADJUST | agregar ADJUSTMENTS.csv ACCOUNTS.csv ENTRY.csv AUDIT_USER | modificar ADJUSTMENTS.csv ACCOUNTS.csv B|N|F ACCOUNT_TO_ADJUST ENTRY.csv AUDIT_USER | eliminar ADJUSTMENTS.csv B|N|F ACCOUNT_TO_ADJUST";
const CTAJU04_USAGE: &str = "contable ctaju04 resumir MAPPINGS.csv ADJUSTMENTS.csv YYYY-MM B|N|F";
const CTIND01_USAGE: &str = "contable ctind01 crear | importar LEGACY.csv | listar ADJUSTED_ACCOUNTS.csv | consultar ADJUSTED_ACCOUNTS.csv B|N|F ACCOUNT YYYYMM | modificar ADJUSTED_ACCOUNTS.csv B|N|F ACCOUNT YYYYMM APPROVED_VARIATION AUDIT_USER | eliminar ADJUSTED_ACCOUNTS.csv B|N|F ACCOUNT YYYYMM";
const CTPRES30_USAGE: &str = "contable ctpres30 inicializar | exportar BUDGET.csv | listar BUDGET.csv [YYYY-MM|-] [cost-center|income|-] [CENTER|-] [ACCOUNT|-] | agregar|modificar BUDGET.csv ACCOUNTS.csv COST_CENTERS.csv YYYY-MM MN|US cost-center|income CENTER|- 11|13|21|23|- ACCOUNT AMOUNT | eliminar BUDGET.csv YYYY-MM MN|US cost-center|income CENTER|- STATEMENT|- ACCOUNT | importar BUDGET.csv INPUT.csv ACCOUNTS.csv COST_CENTERS.csv overwrite|new-only [--general-tables CTG.csv]";
const CTPRES13_USAGE: &str = "contable ctpres13 BUDGET.csv ACCOUNTS.csv COST_CENTERS.csv RATES.csv|- MN|US YYYY-MM_START YYYY-MM_END RATE_DATE|- S|N 1|2";
const CTPRES15_USAGE: &str = "contable ctpres15 PERIODS STATES BUDGET.csv JOURNAL.csv ACCOUNTS.csv FORMATS.csv RATES.csv COST_CENTERS.csv|- ANNEXES.csv|- DOCUMENT_TYPES.csv|- MN|US YYYY-MM RATE_DATE|- funcion|naturaleza standard|alternate S|N";
const CTPRES16_USAGE: &str = "contable ctpres16 BUDGET.csv JOURNAL.csv ACCOUNTS.csv RATES.csv|- MN|US YYYY-MM_LIMIT RATE_DATE|- auto|income|cost-center summary|summary-detail|detail SUMMARY_DIGITS DETAIL_DIGITS BREAK_DIGITS ACCOUNT_START|- ACCOUNT_END|- S|N TITLE1 TITLE2";
const CPPROA01_USAGE: &str = "contable cpproa01 inicializar | exportar BUDGET.csv ANNEXES.csv | listar BUDGET.csv ANNEXES.csv PROJECT|- YEAR|- MONTH|- PARTIDA|- | consultar BUDGET.csv ANNEXES.csv PROJECT_TYPE PROJECT YEAR MONTH PARTIDA_TYPE PARTIDA | buscar BUDGET.csv ANNEXES.csv QUERY | agregar|modificar BUDGET.csv ANNEXES.csv PROJECT_TYPE PROJECT YEAR MONTH PARTIDA_TYPE PARTIDA AMOUNT_MN AMOUNT_US | eliminar BUDGET.csv ANNEXES.csv PROJECT_TYPE PROJECT YEAR MONTH PARTIDA_TYPE PARTIDA | importar BUDGET.csv INPUT.csv ANNEXES.csv overwrite|new-only | reporte BUDGET.csv ANNEXES.csv PROJECT_TYPE PROJECT_START|- PROJECT_END|-";
const CTPROA05_USAGE: &str = "contable ctproa05 PERIODS.csv STATES.csv PROJECT_BUDGET.csv JOURNAL.csv ACCOUNTS.csv COST_CENTERS.csv ANNEXES.csv PROJECT_TYPE PROJECT YYYY-MM CENTER_START|- CENTER_END|- MN|US";
const CTPRES12_USAGE: &str = "contable ctpres12 BUDGET.csv JOURNAL.csv ACCOUNTS.csv COST_CENTERS.csv|- RATES.csv|- MN|US YYYY-MM_LIMIT RATE_DATE|- 2|3|8 S|N CENTER_START|- CENTER_END|- 1|2";
const CTPCDCB_USAGE: &str = "contable ctpcdcb BUDGET.csv JOURNAL.csv ACCOUNTS.csv COST_CENTERS.csv RATES.csv|- CTANAR.csv ANNEXES.csv MN|US YYYY-MM_LIMIT RATE_DATE|- CENTER_START CENTER_END REFERENCE_ANNEX_START|- REFERENCE_ANNEX_END|-";
const CTPRES17_USAGE: &str = "contable ctpres17 BUDGET.csv JOURNAL.csv ACCOUNTS.csv COST_CENTERS.csv|- RATES.csv|- MN|US YYYY-MM_LIMIT RATE_DATE|- 2|3|8 S|N CENTER_START|- CENTER_END|- 1|2";
const CTPRES40_USAGE: &str = "contable ctpres40 BUDGET.csv JOURNAL.csv STATES.csv ACCOUNTS.csv COST_CENTERS.csv RATES.csv|- MN|US YYYY-MM_LIMIT RATE_DATE|- CENTER_START CENTER_END [--selected-centers CENTERS.csv] [--include-unclassified] [--rubric-table 12|72 GENERAL_TABLES.csv]";
const CTCUEN02_USAGE: &str =
    "contable ctcuen02 JOURNAL ACCOUNTS YEAR MN|US ACCOUNT_2_OR_3_DIGITS MONTH_START MONTH_END";
const COMPROBANTES_RELACION_USAGE: &str = "contable comprobantes relacion STATES JOURNAL mes YYYY-MM todos|pendientes|descuadrados VOUCHER_START VOUCHER_END | contable comprobantes relacion STATES JOURNAL subdiario SUBJOURNAL VOUCHER_START VOUCHER_END";
const COMPROBANTES_BIMONEDA_USAGE: &str = "contable comprobantes bimoneda STATES JOURNAL SUBJOURNAL VOUCHER_START VOUCHER_END 1|2|3 completa|media GLOSA_CHARS";
const COMPROBANTES_REPORTE_USAGE: &str = "contable comprobantes reporte STATES JOURNAL SUBJOURNAL VOUCHER_START VOUCHER_END 1|2 [SUBJOURNALS|-]";
const COMPROBANTES_TOTALES_USAGE: &str = "contable comprobantes totales STATES JOURNAL";
const CTMOVI26_USAGE: &str = "contable ctmovi26 STATES JOURNAL | contable ctmovi26 anual CTTABL STATES JOURNAL YYYY comprobantes|registros";
const COMPROBANTES_FALTANTES_USAGE: &str = "contable comprobantes faltantes STATES YYYY-MM SUBJOURNAL VOUCHER_START VOUCHER_END todos|faltantes";
const CTMOVI14_USAGE: &str =
    "contable ctmovi14 STATES YYYY-MM SUBJOURNAL VOUCHER_START VOUCHER_END todos|faltantes";
const CTMOVI17_USAGE: &str = "contable ctmovi17 generar SETTINGS.csv ACCOUNTS.csv ANNEXES.csv DOCUMENT_TYPES.csv SUBJOURNALS.csv JOURNAL.csv PENSION_RATES.csv EXCHANGE_RATES.csv PENSION_RECEIPT.csv";
const CTCUAFP1_USAGE: &str = "contable ctcuafp1 inicializar | listar RECORDS.csv [YYYYMM] | consultar RECORDS.csv YYYYMM EMPLOYEE_CODE | agregar RECORDS.csv ENTRY.csv | modificar RECORDS.csv YYYYMM EMPLOYEE_CODE ENTRY.csv | eliminar RECORDS.csv YYYYMM EMPLOYEE_CODE | generar YYYYMM COMPANY_RUC RECORDS.csv OUTPUT_DIR";
const CTMOVI04_USAGE: &str = "contable ctmovi04 STATES JOURNAL mes YYYY-MM todos|pendientes|descuadrados VOUCHER_START VOUCHER_END | contable ctmovi04 STATES JOURNAL subdiario SUBJOURNAL VOUCHER_START VOUCHER_END";
const CTMOVI06_USAGE: &str =
    "contable ctmovi06 STATES JOURNAL SUBJOURNAL VOUCHER_START VOUCHER_END 1|2 [SUBJOURNALS|-]";
const CTVARI04_USAGE: &str = "contable ctvari04 STATES JOURNAL YYYY-MM_START YYYY-MM_END SUBJOURNAL VOUCHER_START VOUCHER_END 1|2 [SUBJOURNALS|-]";
const COMPROBANTES_ELIMINAR_USAGE: &str = "contable comprobantes eliminar PERIODS STATES JOURNAL SUBJOURNAL VOUCHER JOURNAL_OUT STATES_OUT";
const CTMOVI05_USAGE: &str =
    "contable ctmovi05 PERIODS STATES JOURNAL SUBJOURNAL VOUCHER JOURNAL_OUT STATES_OUT";
const COMPROBANTES_CONVERTIR_USAGE: &str = concat!(
    "contable comprobantes convertir RATES MN|US M|V VOUCHER | ",
    "contable comprobantes convertir MN|US C RATE VOUCHER | ",
    "contable comprobantes convertir RATES MN|US F RATE_DATE buy|sell VOUCHER | ",
    "contable ctmovi01 convertir RATES MN|US M|V VOUCHER | ",
    "contable ctmovi01 convertir MN|US C RATE VOUCHER | ",
    "contable ctmovi01 convertir RATES MN|US F RATE_DATE buy|sell VOUCHER"
);
const ASIENTOS_CIERRE_GENERAR_USAGE: &str = concat!(
    "contable asientos-cierre generar PERIODS STATES JOURNAL ACCOUNTS RATES RULES YYYY-12 SEQUENCE [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES] [--opening-entry NEXT_YEAR_JOURNAL DATE SUBJOURNAL VOUCHER]... | ",
    "contable ctmovi99 generar PERIODS STATES JOURNAL ACCOUNTS RATES RULES YYYY-12 SEQUENCE [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES] [--opening-entry NEXT_YEAR_JOURNAL DATE SUBJOURNAL VOUCHER]..."
);
const ASIENTOS_CIERRE_GENERAR_REGISTRAR_USAGE: &str = "contable asientos-cierre generar-registrar PERIODS STATES JOURNAL ACCOUNTS RATES RULES YYYY-12 SEQUENCE JOURNAL_OUT STATES_OUT SUBJOURNALS [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES] [--opening-entry NEXT_YEAR_JOURNAL DATE SUBJOURNAL VOUCHER]...";
const ASIENTOS_CIERRE_REGISTRAR_MANUAL_USAGE: &str = "contable asientos-cierre registrar-manual PERIODS STATES JOURNAL VOUCHER ACCOUNTS RATES RULES 013|014 JOURNAL_OUT STATES_OUT SUBJOURNALS [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";
const ASIENTOS_CIERRE_REGISTRAR_GENERADO_USAGE: &str = "contable asientos-cierre registrar-generado PERIODS STATES JOURNAL VOUCHER ACCOUNTS RATES RULES YYYY-12 SEQUENCE JOURNAL_OUT STATES_OUT SUBJOURNALS [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES] [--opening-entry NEXT_YEAR_JOURNAL DATE SUBJOURNAL VOUCHER]...";
const ASIENTOS_CIERRE_VERIFICAR_USAGE: &str = "contable asientos-cierre verificar-saldos PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-12 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]";
const CTCIER01_USAGE: &str = "contable ctcier01 importar cp1252|cp850 CCI.DBF CID.DBF [ACCOUNTS.csv] | listar CLOSING.csv [QUERY] | buscar CLOSING.csv QUERY | consultar CLOSING.csv SEQUENCE | agregar CLOSING.csv ACCOUNTS.csv SEQUENCE RULE DESCRIPTION VOUCHER OPERATION ACCOUNT TARGET_ACCOUNT | modificar CLOSING.csv ACCOUNTS.csv ROW SEQUENCE RULE DESCRIPTION VOUCHER OPERATION ACCOUNT TARGET_ACCOUNT | eliminar CLOSING.csv ROW";
const CTCIER02_USAGE: &str = "contable ctcier02 emitir CLOSING.csv SEQUENCE";
const COMPROBANTES_CONVERTIR_DETALLE_USAGE: &str = concat!(
    "contable comprobantes convertir-detalle [MN|US] RATES VOUCHER | ",
    "contable ctmovi03 convertir-detalle [MN|US] RATES VOUCHER"
);
const COMPROBANTES_REGISTRAR_USAGE: &str = "contable comprobantes registrar PERIODS STATES JOURNAL VOUCHER ACCOUNTS JOURNAL_OUT STATES_OUT SUBJOURNALS [COST_CENTERS|-] [ANNEXES|-] [DOCUMENT_TYPES|-] [AREAS|-]";
const COMPROBANTES_REGISTRAR_AUTO_USAGE: &str = "contable comprobantes registrar-auto PERIODS STATES JOURNAL VOUCHER ACCOUNTS NUMERATION JOURNAL_OUT STATES_OUT NUMERATION_OUT SUBJOURNALS [COST_CENTERS|-] [ANNEXES|-] [DOCUMENT_TYPES|-] [AREAS|-]";
const COMPROBANTES_CARGA_CSV_USAGE: &str = "contable comprobantes carga-csv plantilla | validar PERIODS STATES JOURNAL INPUT.csv ACCOUNTS SUBJOURNALS keep|auto NUMBERING.csv|- RATES.csv|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [BANK_ACCOUNTS|- BANK_SUBJOURNALS|-] [--exercise-year YYYY] | importar PERIODS STATES JOURNAL INPUT.csv ACCOUNTS SUBJOURNALS keep|auto NUMBERING.csv|- RATES.csv|- JOURNAL_OUT STATES_OUT NUMBERING_OUT|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [BANK_ACCOUNTS|- BANK_SUBJOURNALS|-] [--exercise-year YYYY]";
const CTMOVI35_USAGE: &str = "contable ctmovi35 carga-csv plantilla | validar PERIODS STATES JOURNAL INPUT.csv ACCOUNTS SUBJOURNALS keep|auto NUMBERING.csv|- RATES.csv|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [BANK_ACCOUNTS|- BANK_SUBJOURNALS|-] --exercise-year YYYY | importar PERIODS STATES JOURNAL INPUT.csv ACCOUNTS SUBJOURNALS keep|auto NUMBERING.csv|- RATES.csv|- JOURNAL_OUT STATES_OUT NUMBERING_OUT|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [BANK_ACCOUNTS|- BANK_SUBJOURNALS|-] --exercise-year YYYY";
const CTMOVI47_USAGE: &str = "contable ctmovi47 carga-csv plantilla | validar PERIODS STATES JOURNAL INPUT.csv ACCOUNTS SUBJOURNALS keep|auto NUMBERING.csv|- RATES.csv|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [BANK_ACCOUNTS|- BANK_SUBJOURNALS|-] [--exercise-year YYYY] | importar PERIODS STATES JOURNAL INPUT.csv ACCOUNTS SUBJOURNALS keep|auto NUMBERING.csv|- RATES.csv|- JOURNAL_OUT STATES_OUT NUMBERING_OUT|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [BANK_ACCOUNTS|- BANK_SUBJOURNALS|-] [--exercise-year YYYY]";
const CTMOVI94_USAGE: &str = "contable ctmovi94 carga-csv plantilla | validar PERIODS STATES JOURNAL INPUT.csv ACCOUNTS SUBJOURNALS keep|auto NUMBERING.csv|- RATES.csv|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [BANK_ACCOUNTS|- BANK_SUBJOURNALS|-] [--exercise-year YYYY] | importar PERIODS STATES JOURNAL INPUT.csv ACCOUNTS SUBJOURNALS keep|auto NUMBERING.csv|- RATES.csv|- JOURNAL_OUT STATES_OUT NUMBERING_OUT|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [BANK_ACCOUNTS|- BANK_SUBJOURNALS|-] [--exercise-year YYYY]";
const CTMOVI49_USAGE: &str = "contable ctmovi49 carga-csv plantilla | validar PERIODS STATES JOURNAL INPUT.csv ACCOUNTS SUBJOURNALS keep|auto NUMBERING.csv|- RATES.csv|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [BANK_ACCOUNTS|- BANK_SUBJOURNALS|-] --exercise-year YYYY | importar PERIODS STATES JOURNAL INPUT.csv ACCOUNTS SUBJOURNALS keep|auto NUMBERING.csv|- RATES.csv|- JOURNAL_OUT STATES_OUT NUMBERING_OUT|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [BANK_ACCOUNTS|- BANK_SUBJOURNALS|-] --exercise-year YYYY";
const CTMOVI32_USAGE: &str = "contable ctmovi32 validar YYYY CC.csv CD.csv PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS RATES|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [buy|sell|-] | importar YYYY CC.csv CD.csv PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS RATES|- JOURNAL_OUT STATES_OUT COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [buy|sell|-] | validar-dbf YYYY cp1252|cp850 CC.DBF CD.DBF PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS RATES|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [buy|sell|-] | importar-dbf YYYY cp1252|cp850 CC.DBF CD.DBF PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS RATES|- JOURNAL_OUT STATES_OUT COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv [buy|sell|-]";
const CTMOVI54_USAGE: &str = "contable ctmovi54 plantilla | validar INPUT.csv PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS keep|auto NUMBERING|- RATES|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv buy|sell|- | importar INPUT.csv PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS keep|auto NUMBERING|- RATES|- JOURNAL_OUT STATES_OUT NUMBERING_OUT|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES.csv buy|sell|-";
const CTMOVC81_USAGE: &str = "contable ctmovc81 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv HEADER.csv WAREHOUSE_PARTS.csv SELECTED_PARTS.csv ENTRY_DATE_START ENTRY_DATE_END [RATES.csv|-] [GENERAL_TABLES.csv|-] [--system-settings RAW_CTG.csv]";
const CTMOVI41_USAGE: &str = "contable ctmovi41 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv PURCHASE_HEADER.csv ORDERS.csv WAREHOUSE_RECEIPTS.csv ORDER_LINES.csv SELECTED_RECEIPTS.csv COMPANY ORDER_NUMBER [RATES.csv|-] [GENERAL_TABLES.csv|-] [--system-settings RAW_CTG.csv]";
const COMPROBANTES_TRANSFERIR_CSV_USAGE: &str = "contable comprobantes transferir-csv mes STATES JOURNAL YYYY-MM JOURNAL_OUT STATES_OUT | subdiario STATES JOURNAL YYYY SUBJOURNAL VOUCHER_START VOUCHER_END JOURNAL_OUT STATES_OUT";
const COMPROBANTES_CARGAR_TRANSFERENCIA_USAGE: &str = "contable comprobantes cargar-transferencia PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS TRANSFER_JOURNAL TRANSFER_STATES JOURNAL_OUT STATES_OUT COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- [AREAS|-]";
const COMPROBANTES_PAGO_USAGE: &str = "append --payment-program SETTINGS METHODS PGP01|PGP02 SP|CO PROGRAM to comprobantes agregar, agregar-auto, modificar, registrar, or registrar-auto";
const CTBANC01_USAGE: &str = "contable ctbanc01 JOURNAL ACCOUNTS BANK_ACCOUNTS YYYY-MM-DD MN|US|XX";
const CTBANC02_USAGE: &str = "contable ctbanc02 JOURNAL ACCOUNTS BANK_ACCOUNTS YYYY-MM-DD YYYY-MM-DD BANK_START BANK_END document-date|document-type|voucher-date S|N";
const CTBANC03_USAGE: &str = "contable ctbanc03 JOURNAL ACCOUNTS BANK_ACCOUNTS YYYY-MM-DD MN|US|XX";
const CTBANC04_USAGE: &str = "contable ctbanc04 JOURNAL ACCOUNTS BANK_ACCOUNTS YYYY-MM-DD MN|US|XX";
const TIPO_CAMBIO_USAGE: &str = "contable tipo-cambio crear | agregar RATES.csv DATE CURRENCY BUY SELL | modificar RATES.csv DATE CURRENCY BUY SELL | eliminar RATES.csv DATE CURRENCY | consultar RATES.csv DATE CURRENCY | emitir RATES.csv DATE | resolver M|V RATES.csv DATE CURRENCY | resolver F RATES.csv DATE CURRENCY RATE_DATE buy|sell | resolver C DATE CURRENCY RATE";
const CTCAMB01_USAGE: &str = "contable ctcamb01 importar CTCAMB.csv CENTURY_PREFIX [--legacy-out LEGACY.csv] | crear | agregar RATES.csv DATE CURRENCY BUY SELL | modificar RATES.csv DATE CURRENCY BUY SELL | eliminar RATES.csv DATE CURRENCY | consultar RATES.csv DATE CURRENCY | emitir RATES.csv DATE";
const CTCAMB02_USAGE: &str = "contable ctcamb02 aplicar RATES.csv CURRENCY START_DATE END_DATE";
const CTCAMB03_USAGE: &str = "contable ctcamb03 RATES.csv DATE [CURRENCY]";
const CTPLAN06_USAGE: &str = "contable ctplan06 ACCOUNTS.csv ACCOUNT_START|- ACCOUNT_END|-";
const CTCHEQ07_USAGE: &str = "contable ctcheq07 crear | importar PCU.csv | importar-sincronizado PCU.csv ANNEXES.csv ANNEX_TYPES.csv OUTPUT_DIR | listar BANK_ACCOUNTS.csv [QUERY] | agregar BANK_ACCOUNTS.csv ACCOUNTS.csv CODE DESCRIPTION BANK_NAME ACCOUNT_NUMBER MN|US ENTITY REPORT_TYPE REPORT_ORDER|- LEDGER_ACCOUNT | modificar BANK_ACCOUNTS.csv ACCOUNTS.csv CODE DESCRIPTION BANK_NAME ACCOUNT_NUMBER MN|US ENTITY REPORT_TYPE REPORT_ORDER|- LEDGER_ACCOUNT | eliminar BANK_ACCOUNTS.csv CODE | aplicar-equivalencias BANK_ACCOUNTS.csv CTUTIL50_UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv | sincronizar BANK_ACCOUNTS.csv ANNEXES.csv ANNEX_TYPES.csv | agregar-sincronizado BANK_ACCOUNTS.csv ACCOUNTS.csv ANNEXES.csv ANNEX_TYPES.csv OUTPUT_DIR CODE DESCRIPTION BANK_NAME ACCOUNT_NUMBER MN|US ENTITY REPORT_TYPE REPORT_ORDER|- LEDGER_ACCOUNT | modificar-sincronizado BANK_ACCOUNTS.csv ACCOUNTS.csv ANNEXES.csv ANNEX_TYPES.csv OUTPUT_DIR CODE DESCRIPTION BANK_NAME ACCOUNT_NUMBER MN|US ENTITY REPORT_TYPE REPORT_ORDER|- LEDGER_ACCOUNT | eliminar-sincronizado BANK_ACCOUNTS.csv ANNEXES.csv ANNEX_TYPES.csv OUTPUT_DIR CODE";
const CTTRAN01_USAGE: &str = "contable cttran01 (alias transferencias) importar RAW_EXPORT.csv | aplicar-equivalencias TRANSFERS.csv CTUTIL50_UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv | listar TRANSFERS.csv CENTERS.csv ACCOUNTS.csv [QUERY] | agregar TRANSFERS.csv CENTERS.csv ACCOUNTS.csv CENTER DEBIT_ACCOUNT CREDIT_ACCOUNT FACTOR [TT_COSDIS|-] | modificar TRANSFERS.csv CENTERS.csv ACCOUNTS.csv ROW CENTER DEBIT_ACCOUNT CREDIT_ACCOUNT FACTOR [TT_COSDIS|-] | eliminar TRANSFERS.csv ROW";
const TIPOS_DOCUMENTO_USAGE: &str = "contable tipos-documento crear | importar CTG.csv | agregar TYPES.csv HEADERS.csv 06|15 CODE NAME SIDE|- | modificar TYPES.csv HEADERS.csv 06|15 OLD_CODE NEW_CODE NAME SIDE|- | eliminar TYPES.csv 06|15 CODE | consultar TYPES.csv 06|15 CODE | listar TYPES.csv 06|15|- [QUERY]";
const CTDOCF01_USAGE: &str = "contable ctdocf01 crear | importar DCR.csv | agregar DCR.csv GENERAL_TABLES.csv OUTPUT_DIR CODE NAME SUNAT_CODE|- [--audit-user USER] | modificar DCR.csv GENERAL_TABLES.csv OUTPUT_DIR CODE NAME SUNAT_CODE|- | eliminar DCR.csv CODE | consultar DCR.csv CODE | listar DCR.csv [QUERY]";
const CTCHEQ02_USAGE: &str =
    "contable ctcheq02 PCH_CSV BANK_ACCOUNTS YYYY-MM-DD YYYY-MM-DD BANK_START BANK_END S|N";
const CTCHEQ09_USAGE: &str = "contable ctcheq09 PCH_CSV ANNEXES YYYY-MM-DD YYYY-MM-DD ANNEX_START_TYPE ANNEX_START_CODE ANNEX_END_TYPE ANNEX_END_CODE";
const TABLAS_GENERALES_CABECERAS_USAGE: &str = "contable tablas-generales cabeceras importar CTTABE.csv | consultar HEADERS.csv TABLE_CODE | modificar-descripcion HEADERS.csv TABLE_CODE DESCRIPTION";
const CTTABE01_USAGE: &str = "contable cttabe01 importar CTTABE.csv | consultar HEADERS.csv TABLE_CODE | modificar-descripcion HEADERS.csv TABLE_CODE DESCRIPTION | crear HEADERS.csv CTG.csv TABLE_CODE TABLE_NAME|- KEY_LENGTH U|P DETAILED_DESCRIPTION OUTPUT_DIR | eliminar HEADERS.csv CTG.csv TABLE_CODE OUTPUT_DIR";
const TABLAS_GENERALES_USAGE: &str = "contable tablas-generales emitir CTG.csv [TABLE_CODE|-] | listar CTG.csv [TABLE_CODE|-] | consultar CTG.csv TABLE_CODE CODE | agregar CTG.csv ENTRY.csv | modificar CTG.csv TABLE_CODE CODE ENTRY.csv | eliminar CTG.csv TABLE_CODE CODE";
const CTCHEQ10_USAGE: &str = "contable ctcheq10 PCH_CSV BANK_ACCOUNTS BANK_ACCOUNT";
const CTCHEQ04_USAGE: &str = "contable ctcheq04 importar FORMATC.csv | listar FORMAT.csv [QUERY] | consultar FORMAT.csv CONTROL | agregar FORMAT.csv CONTROL ROW COLUMN VALUE_TYPE DISPLAY_FORMAT WIDTH FIELD_STATE FIELD_KIND LABEL | modificar FORMAT.csv CONTROL FIELD VALUE | eliminar FORMAT.csv CONTROL";
const CTCHEQ05_USAGE: &str = "contable ctcheq05 PCH_CSV BANK_ACCOUNTS JOURNAL ANNEXES ACCOUNTS CHEQUE_FORMAT BANK_ACCOUNT CHEQUE_START CHEQUE_END [10|12|15|20_CPI] | contable ctcheq05 texto CTCHEQ05.csv";
const CTCHEQ06_USAGE: &str =
    "contable ctcheq06 PCH_CSV BANK_ACCOUNTS JOURNAL ANNEXES BANK_ACCOUNT CHEQUE_START CHEQUE_END";
const COMPROBANTES_BANCOS_USAGE: &str = "contable comprobantes bancos generar RECEIPT CONCEPTS JOURNAL ACCOUNTS BANK_ACCOUNTS MOVEMENTS DETAILS SUBJOURNALS BANK_SUBJOURNALS DOCUMENT_TYPES RATES | contable comprobantes bancos movimientos inicializar|importar|agregar|modificar|eliminar|consultar ... | contable comprobantes bancos detalles inicializar|importar|aplicar-equivalencias|agregar|modificar|eliminar|consultar ...";
const CTMANB01_USAGE: &str = "contable ctmanb01 movimientos|detalles inicializar|importar|agregar|modificar|eliminar|consultar ...";
const CTMANB04_USAGE: &str = "contable ctmanb04 RECEIPT CONCEPTS JOURNAL ACCOUNTS BANK_ACCOUNTS MOVEMENTS DETAILS SUBJOURNALS BANK_SUBJOURNALS DOCUMENT_TYPES RATES";
const COMPROBANTES_CHEQUES_USAGE: &str = "contable comprobantes cheques generar RECEIPT DETAILS JOURNAL ACCOUNTS BANK_ACCOUNTS SUBJOURNALS DOCUMENT_TYPES RATES";
const CTCHEQ01_USAGE: &str = "contable ctcheq01 generar RECEIPT.csv DETAILS.csv JOURNAL.csv ACCOUNTS.csv BANK_ACCOUNTS.csv SUBJOURNALS.csv DOCUMENT_TYPES.csv RATES.csv";
const COMPROBANTES_CHEQUES_AUTO_USAGE: &str = "contable comprobantes cheques-auto conceptos inicializar | importar CTG_CSV ACCOUNTS | aplicar-equivalencias CONCEPTS CTUTIL50_UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv | agregar|modificar CONCEPTS ACCOUNTS CODE ACCOUNT D|H NAME | eliminar CONCEPTS ACCOUNTS CODE | consultar CONCEPTS ACCOUNTS [QUERY] | contable comprobantes cheques-auto generar RECEIPT DETAILS CONCEPTS JOURNAL ACCOUNTS BANK_ACCOUNTS SUBJOURNALS DOCUMENT_TYPES RATES";
const CTCHEQ08_USAGE: &str = "contable ctcheq08 conceptos inicializar | importar CTG_CSV ACCOUNTS | aplicar-equivalencias CONCEPTS CTUTIL50_UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv | agregar|modificar CONCEPTS ACCOUNTS CODE ACCOUNT D|H NAME | eliminar CONCEPTS ACCOUNTS CODE | consultar CONCEPTS ACCOUNTS [QUERY] | contable ctcheq08 generar RECEIPT DETAILS CONCEPTS JOURNAL ACCOUNTS BANK_ACCOUNTS SUBJOURNALS DOCUMENT_TYPES RATES";
const ESTADO_CONCILIACION_USAGE: &str = "contable conciliacion comparar BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS STATEMENT_MOVEMENTS ACCOUNTING_MOVEMENTS BANK STATEMENT [MANUAL_PAIRS|-] [HISTORY|-] [INITIAL_ENTRIES|-] [DATE_MODE:1|2] | contable conciliacion definitivo BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS STATEMENT_MOVEMENTS ACCOUNTING_MOVEMENTS BANK STATEMENT HISTORY [MANUAL_PAIRS|-] [INITIAL_ENTRIES|-] [DATE_MODE:1|2] | contable conciliacion control consultar HISTORY [QUERY] | contable conciliacion reporte-documentos carga-inicial ENTRIES BANK_START BANK_END DATE_START DATE_END | contable conciliacion reporte-documentos pendientes MOVEMENTS HISTORY BANK_START BANK_END DATE_START DATE_END | contable conciliacion reporte-documentos estado-cuenta BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS HISTORY BANK_START BANK_END DATE_START DATE_END | contable conciliacion reporte-documentos manuales COMPARISON BANK_START BANK_END DATE_START DATE_END | contable conciliacion reportes cancelacion-documentos HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END | contable conciliacion reportes movimiento-contable-bancario PERIODS STATES JOURNAL ACCOUNTS RATES BANK_ACCOUNTS MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES] | contable conciliacion reportes resumen-conciliacion HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END | contable conciliacion reportes pendientes-comparativo HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END | contable conciliacion reportes pendientes-rubro HISTORY BANK_ACCOUNTS MN|US BANK_START BANK_END | contable conciliacion consultas movimiento-contable-banco MOVEMENTS HISTORY [QUERY] | contable conciliacion consultas movimientos-estado-banco BANK_ACCOUNTS DOCUMENT_TYPES STATEMENTS MOVEMENTS HISTORY [QUERY] | contable conciliacion transferir-pendientes HISTORY BANK TARGET_YEAR | contable conciliacion desconciliar HISTORY BANK ultima|todas KEEP_MANUAL:S|N | contable conciliacion manuales exportar HISTORY BANK STATEMENT";
const SUNAT_CPE_USAGE: &str = "contable sunat cpe consultar RUC TYPE SERIES NUMBER DD/MM/YYYY AMOUNT | contable sunat cpe consultar-soap ISSUER_RUC TYPE SERIES NUMBER RECIPIENT_TYPE RECIPIENT_NUMBER DD/MM/YYYY AMOUNT AUTHORIZATION";
const CTPRXM_USAGE: &str = "contable ctprxm plantilla | listar SETTINGS.csv [RUC] | guardar SETTINGS.csv|- OUTPUT.csv RUC SOL_USER_ENV SOL_PASSWORD_ENV CLIENT_ID_ENV CLIENT_SECRET_ENV API_URL|- TOKEN_URL|- USER | validar [SETTINGS.csv RUC]";
const CTMAYO07_USAGE: &str = "contable ctmayo07 JOURNAL ACCOUNTS STATES|- MN|US ACCOUNT_START ACCOUNT_END YYYY-MM_START YYYY-MM_END principal|movimientos S|N YYYY-MM-DD|- [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-]";
const CTMAYO08_USAGE: &str = "contable ctmayo08 JOURNAL ACCOUNTS STATES|- MN|US ACCOUNT_START ACCOUNT_END YYYY-MM_START YYYY-MM_END principal|movimientos S|N YYYY-MM-DD|- [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-]";
const CTMAYO06_USAGE: &str = "contable ctmayo06 JOURNAL ACCOUNTS MN|US YYYY-MM ACCOUNT_START ACCOUNT_END S|N standard|6.1 1|2";
const CTDIAR05_USAGE: &str = "contable ctdiar05 JOURNAL ACCOUNTS SUBJOURNALS MN|US YYYY-MM SUBJOURNAL_START SUBJOURNAL_END 2|3|12 standard|5.1 S|N";
const CTMAYO43_USAGE: &str = "contable ctmayo43 JOURNAL ACCOUNTS STATES|- MN|US YYYY-MM_START YYYY-MM_END principal|movimientos S|N [--fields CONFIG.csv|-] [--cost-centers CSV|-] [--references ANNEXES|- DOCUMENT_TYPES|-]";
const CTMAYO44_USAGE: &str = "contable ctmayo44 disponibles | plantilla | listar CONFIG.csv|- | agregar|quitar CONFIG.csv|- FIELD | mover CONFIG.csv|- FIELD POSITION";

fn comprobantes_bancos(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::comprobantes_bancos as bancos;
    let out = io::stdout().lock();
    let Some(table) = args.get(3) else {
        return Err(COMPROBANTES_BANCOS_USAGE.into());
    };
    let Some(operation) = args.get(4) else {
        return Err(COMPROBANTES_BANCOS_USAGE.into());
    };

    match (
        table.to_string_lossy().as_ref(),
        operation.to_string_lossy().as_ref(),
        args.len(),
    ) {
        ("generar", _, 15) => bancos::generar(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            Path::new(&args[13]),
            Path::new(&args[14]),
            out,
        ),
        ("movimientos", "inicializar", 5) => bancos::inicializar_movimientos(out),
        ("movimientos", "importar", 6) => bancos::importar_movimientos(Path::new(&args[5]), out),
        ("movimientos", "agregar", 11) => bancos::agregar_movimiento(
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            out,
        ),
        ("movimientos", "modificar", 11) => bancos::modificar_movimiento(
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            out,
        ),
        ("movimientos", "eliminar", 9) => bancos::eliminar_movimiento(
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            out,
        ),
        ("movimientos", "consultar", 6 | 7) => {
            let query = args
                .get(6)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default();
            bancos::consultar_movimientos(Path::new(&args[5]), query.as_ref(), out)
        }
        ("detalles", "inicializar", 5) => bancos::inicializar_detalles(out),
        ("detalles", "importar", 6) => bancos::importar_detalles(Path::new(&args[5]), out),
        ("detalles", "aplicar-equivalencias", 10) => {
            let updates = contabilidad::ctutil50::load_validated_updates(
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                &["bank_movements"],
            )?;
            let updates: Vec<_> = updates
                .into_iter()
                .map(
                    |update| contabilidad::comprobantes_bancos::BankMovementEquivalenceUpdate {
                        line: update.line,
                        record_key: update.record_key,
                        field: update.field,
                        source_account: update.source_account,
                        target_account: update.target_account,
                    },
                )
                .collect();
            bancos::aplicar_equivalencias_detalles(
                Path::new(&args[5]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                &updates,
                out,
            )
        }
        ("detalles", "agregar", 15) => bancos::agregar_detalle(
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            &args[14].to_string_lossy(),
            out,
        ),
        ("detalles", "modificar", 15) => bancos::modificar_detalle(
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            &args[14].to_string_lossy(),
            out,
        ),
        ("detalles", "eliminar", 9) => bancos::eliminar_detalle(
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            out,
        ),
        ("detalles", "consultar", 8) => bancos::consultar_detalles(
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            out,
        ),
        _ => Err(COMPROBANTES_BANCOS_USAGE.into()),
    }
}

fn comprobantes_cheques(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 12 || args[3] != "generar" {
        return Err(COMPROBANTES_CHEQUES_USAGE.into());
    }
    generar_comprobante_cheque(args, 4)
}

fn ctcheq01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() != 11 || args[2] != "generar" {
        return Err(CTCHEQ01_USAGE.into());
    }
    generar_comprobante_cheque(args, 3)
}

fn generar_comprobante_cheque(
    args: &[std::ffi::OsString],
    first_path: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctcheq01::generar(
        Path::new(&args[first_path]),
        Path::new(&args[first_path + 1]),
        Path::new(&args[first_path + 2]),
        Path::new(&args[first_path + 3]),
        Path::new(&args[first_path + 4]),
        Path::new(&args[first_path + 5]),
        Path::new(&args[first_path + 6]),
        Path::new(&args[first_path + 7]),
        io::stdout().lock(),
    )
}

fn comprobantes_cheques_auto(
    args: &[std::ffi::OsString],
    usage: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctcheq08 as automatic;
    let text = |index: usize| args[index].to_string_lossy().into_owned();
    let path = |index: usize| Path::new(&args[index]);
    match (args.get(3).and_then(|value| value.to_str()), args.len()) {
        (Some("conceptos"), 5) if args[4] == "inicializar" => {
            automatic::inicializar(io::stdout().lock())
        }
        (Some("conceptos"), 7) if args[4] == "importar" => {
            automatic::importar(path(5), path(6), io::stdout().lock())
        }
        (Some("conceptos"), 10) if args[4] == "aplicar-equivalencias" => {
            let updates = contabilidad::ctutil50::load_validated_updates(
                path(6),
                path(7),
                path(8),
                path(9),
                &["automatic_cheques_60"],
            )?;
            let updates: Vec<_> = updates
                .into_iter()
                .map(
                    |update| contabilidad::ctcheq08::AutomaticChequeEquivalenceUpdate {
                        line: update.line,
                        record_key: update.record_key,
                        field: update.field,
                        source_account: update.source_account,
                        target_account: update.target_account,
                    },
                )
                .collect();
            automatic::aplicar_equivalencias(
                path(5),
                path(8),
                path(9),
                &updates,
                io::stdout().lock(),
            )
        }
        (Some("conceptos"), 11) if matches!(args[4].to_str(), Some("agregar" | "modificar")) => {
            let run = if args[4] == "agregar" {
                automatic::agregar
            } else {
                automatic::modificar
            };
            run(
                path(5),
                path(6),
                &text(7),
                &text(8),
                &text(9),
                &text(10),
                io::stdout().lock(),
            )
        }
        (Some("conceptos"), 8) if args[4] == "eliminar" => {
            automatic::eliminar(path(5), path(6), &text(7), io::stdout().lock())
        }
        (Some("conceptos"), 7 | 8) if args[4] == "consultar" => {
            let query = args.get(7).map(|_| text(7)).unwrap_or_default();
            automatic::consultar(path(5), path(6), &query, io::stdout().lock())
        }
        (Some("generar"), 13) => automatic::generar(
            path(4),
            path(5),
            path(6),
            path(7),
            path(8),
            path(9),
            path(10),
            path(11),
            path(12),
            io::stdout().lock(),
        ),
        _ => Err(usage.into()),
    }
}

fn ctcheq08(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    if args.len() < 3 {
        return Err(CTCHEQ08_USAGE.into());
    }
    let mut grouped_args = Vec::with_capacity(args.len() + 1);
    grouped_args.push(args[0].clone());
    grouped_args.push(std::ffi::OsString::from("comprobantes"));
    grouped_args.push(std::ffi::OsString::from("cheques-auto"));
    grouped_args.extend(args[2..].iter().cloned());
    comprobantes_cheques_auto(&grouped_args, CTCHEQ08_USAGE)
}

fn cargar_transferencia_ctutil07(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::comprobantes::transferencia_csv::cargar_reemplazando(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        Path::new(&args[8]),
        Path::new(&args[9]),
        Path::new(&args[10]),
        Path::new(&args[11]),
        optional_path(args, 12),
        optional_path(args, 13),
        optional_path(args, 14),
        optional_path(args, 15),
        io::stdout().lock(),
    )
}

fn ejecutar_ctplex01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    let usage = "usage: contable ctplex01 crear | importar LEGACY_EXPORT.csv | listar ACCOUNTS.csv [QUERY] | consultar ACCOUNTS.csv CODE | agregar ACCOUNTS.csv CODE DESCRIPTION TYPE | modificar ACCOUNTS.csv CODE DESCRIPTION TYPE | eliminar ACCOUNTS.csv CODE";
    match (args.get(2).and_then(|verb| verb.to_str()), args.len()) {
        (Some("crear"), 3) => contabilidad::ctplex01::crear(io::stdout().lock()),
        (Some("importar"), 4) => {
            contabilidad::ctplex01::importar(Path::new(&args[3]), io::stdout().lock())
        }
        (Some("listar"), 4 | 5) => contabilidad::ctplex01::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        ),
        (Some("consultar"), 5) => {
            contabilidad::ctplex01::consultar(Path::new(&args[3]), &text(4), io::stdout().lock())
        }
        (Some("agregar"), 7) => contabilidad::ctplex01::agregar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            io::stdout().lock(),
        ),
        (Some("modificar"), 7) => contabilidad::ctplex01::modificar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            &text(6),
            io::stdout().lock(),
        ),
        (Some("eliminar"), 5) => {
            contabilidad::ctplex01::eliminar(Path::new(&args[3]), &text(4), io::stdout().lock())
        }
        _ => Err(usage.into()),
    }
}

fn ejecutar_ctplex03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let text = |index: usize| args[index].to_string_lossy();
    let usage = "usage: contable ctplex03 listar EXTERNAL_ACCOUNTS.csv START END | agrupar EXTERNAL_ACCOUNTS.csv COMPANY_ACCOUNTS.csv START END";
    match (args.get(2).and_then(|verb| verb.to_str()), args.len()) {
        (Some("listar"), 6) => contabilidad::ctplex03::listar(
            Path::new(&args[3]),
            &text(4),
            &text(5),
            io::stdout().lock(),
        ),
        (Some("agrupar"), 7) => contabilidad::ctplex03::agrupar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &text(5),
            &text(6),
            io::stdout().lock(),
        ),
        _ => Err(usage.into()),
    }
}

fn ejecutar_equivalencias_cuentas_bancos(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let updates = contabilidad::ctutil50::load_validated_updates(
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &["bank_accounts"],
    )?;
    let updates: Vec<_> = updates
        .into_iter()
        .map(
            |update| contabilidad::cuentas_bancos::BankAccountEquivalenceUpdate {
                line: update.line,
                record_key: update.record_key,
                field: update.field,
                source_account: update.source_account,
                target_account: update.target_account,
            },
        )
        .collect();
    contabilidad::cuentas_bancos::aplicar_equivalencias(
        Path::new(&args[3]),
        &updates,
        io::stdout().lock(),
    )
}

fn ejecutar_cambio_cuenta_banco_sincronizado(
    args: &[std::ffi::OsString],
    agregar: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let fields = args[8..17]
        .iter()
        .map(|value| value.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    let operation = if agregar {
        contabilidad::ctcheq07::agregar_sincronizado
    } else {
        contabilidad::ctcheq07::modificar_sincronizado
    };
    operation(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &fields[0],
        &fields[1],
        &fields[2],
        &fields[3],
        &fields[4],
        &fields[5],
        &fields[6],
        &fields[7],
        &fields[8],
    )
}

fn ejecutar_equivalencias_transferencias(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let updates = contabilidad::ctutil50::load_validated_updates(
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &["transfers"],
    )?;
    let updates: Vec<_> = updates
        .into_iter()
        .map(
            |update| contabilidad::transferencias::TransferenciaEquivalenceUpdate {
                line: update.line,
                record_key: update.record_key,
                field: update.field,
                source_account: update.source_account,
                target_account: update.target_account,
            },
        )
        .collect();
    contabilidad::transferencias::aplicar_equivalencias(
        Path::new(&args[3]),
        &updates,
        io::stdout().lock(),
    )
}

fn ejecutar_equivalencias_honorarios(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let updates = contabilidad::ctutil50::load_validated_updates(
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &["honorarios_54"],
    )?;
    let updates: Vec<_> = updates
        .into_iter()
        .map(
            |update| contabilidad::cthono01::HonorariosEquivalenceUpdate {
                line: update.line,
                record_key: update.record_key,
                field: update.field,
                source_account: update.source_account,
                target_account: update.target_account,
            },
        )
        .collect();
    contabilidad::cthono01::aplicar_equivalencias(
        Path::new(&args[3]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &updates,
        io::stdout().lock(),
    )
}

fn ejecutar_equivalencias_diferencia_cambio(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let updates = contabilidad::ctutil50::load_validated_updates(
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &["exchange_regularization_55"],
    )?;
    let updates: Vec<_> = updates
        .into_iter()
        .map(|update| {
            contabilidad::asientos_diferencia_cambio::ExchangeRegularizationEquivalenceUpdate {
                line: update.line,
                record_key: update.record_key,
                field: update.field,
                source_account: update.source_account,
                target_account: update.target_account,
            }
        })
        .collect();
    contabilidad::asientos_diferencia_cambio::aplicar_equivalencias(
        Path::new(&args[3]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &updates,
        io::stdout().lock(),
    )
}

fn ejecutar_equivalencias_fasb52(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    let updates = contabilidad::ctutil50::load_validated_updates(
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &["fasb52_58"],
    )?;
    let updates: Vec<_> = updates
        .into_iter()
        .map(
            |update| contabilidad::asientos_fasb52::Fasb52EquivalenceUpdate {
                line: update.line,
                record_key: update.record_key,
                field: update.field,
                source_account: update.source_account,
                target_account: update.target_account,
            },
        )
        .collect();
    contabilidad::asientos_fasb52::aplicar_equivalencias(
        Path::new(&args[3]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        &updates,
        io::stdout().lock(),
    )
}
pub(crate) fn run(mut args: Vec<OsString>) -> i32 {
    if args.len() < 2 {
        eprintln!("contable: command required");
        return 2;
    }
    ctmovi25::route(&mut args);
    let legacy_import_module = match args[1].to_str() {
        Some("ctmovi35") => Some("CTMOVI35"),
        Some("ctmovi49") => Some("CTMOVI49"),
        _ => None,
    };
    contabilidad::ctmovi01::route(&mut args);
    contabilidad::ctmanb01::route(&mut args);
    contabilidad::ctmanb04::route(&mut args);
    contabilidad::ctmant02::route(&mut args);
    contabilidad::ctmovi03::route(&mut args);
    contabilidad::ctmovi05::route(&mut args);
    contabilidad::ctplab01::route(&mut args);
    contabilidad::ctplan01::route(&mut args);
    contabilidad::ctplan02::route(&mut args);
    contabilidad::ctplan05::route(&mut args);
    contabilidad::ctplan07::route(&mut args);
    contabilidad::ctcons01::route(&mut args);
    contabilidad::ctcons02::route(&mut args);
    contabilidad::ctmovi35::route(&mut args);
    contabilidad::ctmovc81::route(&mut args);
    contabilidad::ctmovi41::route(&mut args);
    contabilidad::ctmovi33::route(&mut args);
    contabilidad::ctmovi37::route(&mut args);
    contabilidad::ctmovi49::route(&mut args);
    contabilidad::ctmovi47::route(&mut args);
    contabilidad::ctmovi94::route(&mut args);
    contabilidad::ctanex01::route(&mut args);
    contabilidad::ctanac01::route(&mut args);
    contabilidad::ctdocu05::route(&mut args);
    contabilidad::ctdocu08::route(&mut args);
    contabilidad::ctmovi17::route(&mut args);
    contabilidad::ctcuafp1::route(&mut args);
    contabilidad::ut0060::route(&mut args);
    contabilidad::ut1030::route(&mut args);
    contabilidad::ut1060::route(&mut args);
    contabilidad::ctdetra01::route(&mut args);
    contabilidad::ctbala09::route(&mut args);
    contabilidad::ctbala14::route(&mut args);
    contabilidad::ctbala16::route(&mut args);
    contabilidad::ctbala34::route(&mut args);
    contabilidad::ctbala40::route(&mut args);
    contabilidad::ctbala18::route(&mut args);
    contabilidad::ctdocu11::route(&mut args);
    contabilidad::cttri08::route(&mut args);
    if args.get(1).is_some_and(|command| command == "ctvari04") {
        return match contabilidad::ctvari04::run(&args) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("contable: {error}");
                2
            }
        };
    }
    if args.len() == 8
        && args[1] == "conciliacion"
        && args[2] == "estados"
        && args[3] == "verificar"
    {
        match contabilidad::conciliacion::estados_cuenta::verificar(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            io::stdout().lock(),
        ) {
            Ok(true) => return 0,
            Ok(false) => return 1,
            Err(error) => {
                eprintln!("contable: {error}");
                return 2;
            }
        }
    }
    if (4..=8).contains(&args.len()) && (args[1] == "journal-check" || args[1] == "journal-totals")
    {
        match contabilidad::comprobantes::run(
            Path::new(&args[2]),
            Path::new(&args[3]),
            args[1] == "journal-totals",
            optional_path(&args, 4),
            optional_path(&args, 5),
            optional_path(&args, 6),
            optional_path(&args, 7),
            io::stdout().lock(),
        ) {
            Ok(true) => return 0,
            Ok(false) => return 1,
            Err(error) => {
                eprintln!("contable: {error}");
                return 2;
            }
        }
    }
    if args.len() == 4 && args[1] == "check-vouchers" {
        match vouchers::check(
            Path::new(&args[2]),
            Path::new(&args[3]),
            io::stdout().lock(),
        ) {
            Ok(true) => return 0,
            Ok(false) => return 1,
            Err(error) => {
                eprintln!("contable: {error}");
                return 2;
            }
        }
    }
    let result = if let Some(result) = comprobantes::ejecutar(&args) {
        result
    } else if let Some(result) = ctelim01::ejecutar(&args) {
        result
    } else if let Some(result) = ctlogc01::ejecutar(&args) {
        result
    } else if let Some(result) = ctctl3::ejecutar(&args) {
        result
    } else if args.len() == 12 && args[1] == "ctmovi03" && args[2] == "consulta-sql" {
        let year = args[7].to_string_lossy();
        let month = args[8].to_string_lossy();
        let status = args[9].to_string_lossy();
        let document_type = (args[10] != "-").then(|| args[10].to_string_lossy().into_owned());
        let document_number_contains =
            (args[11] != "-").then(|| args[11].to_string_lossy().into_owned());
        contabilidad::ctmovi03::consulta_sql(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            contabilidad::ctmovi03::ConsultaSql {
                year: &year,
                month: &month,
                status: &status,
                document_type: document_type.as_deref(),
                document_number_contains: document_number_contains.as_deref(),
            },
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctmovi03" && args[2] == "exportar-adjuntos" {
        contabilidad::ctmovi03::exportar_adjuntos(
            &args[3].to_string_lossy(),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args[1] == "ctplex01" {
        ejecutar_ctplex01(&args)
    } else if args[1] == "ctplex03" {
        ejecutar_ctplex03(&args)
    } else if args[1] == "ctpbis01" {
        contabilidad::ctpbis01::ejecutar(&args)
    } else if args.len() == 10 && args[1] == "sunat" && args[2] == "cpe" && args[3] == "consultar" {
        sunat_consulta_cpe::consultar(
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "ctprxm" && args[2] == "plantilla" {
        contabilidad::ctprxm::plantilla(io::stdout().lock())
    } else if (args.len() == 4 || args.len() == 5) && args[1] == "ctprxm" && args[2] == "listar" {
        contabilidad::ctprxm::listar(
            Path::new(&args[3]),
            args.get(4)
                .map(|value| value.to_string_lossy().into_owned()),
            io::stdout().lock(),
        )
    } else if args.len() == 13 && args[1] == "ctprxm" && args[2] == "guardar" {
        contabilidad::ctprxm::guardar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctprxm" && args[2] == "validar" {
        contabilidad::ctprxm::validar_settings(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "ctprxm" && args[2] == "validar" {
        contabilidad::ctprxm::validar(io::stdout().lock())
    } else if ctmovi60::matches(&args) {
        ctmovi60::run(&args)
    } else if ctmovi60c::matches(&args) {
        ctmovi60c::run(&args)
    } else if ctmovi61::matches(&args) {
        ctmovi61::run(&args)
    } else if ctmovi62::matches(&args) {
        ctmovi62::run(&args)
    } else if args.len() == 13
        && args[1] == "sunat"
        && args[2] == "cpe"
        && args[3] == "consultar-soap"
    {
        sunat_consulta_cpe::consultar_soap(
            sunat_consulta_cpe::SoapCpeRequest {
                issuer_ruc: &args[4].to_string_lossy(),
                document_type: &args[5].to_string_lossy(),
                series: &args[6].to_string_lossy(),
                number: &args[7].to_string_lossy(),
                recipient_document_type: &args[8].to_string_lossy(),
                recipient_document_number: &args[9].to_string_lossy(),
                issue_date: &args[10].to_string_lossy(),
                amount: &args[11].to_string_lossy(),
                authorization_number: &args[12].to_string_lossy(),
            },
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "reportes" && args[2] == "historial" {
        contabilidad::historial_reportes::listar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() >= 3 && args[1] == "usuarios" {
        contabilidad::usuarios::run(&args[2..])
    } else if args
        .get(1)
        .is_some_and(|command| command == "ctmovi37-direct")
    {
        contabilidad::ctmovi37::transferir_a(&args)
    } else if let Some(result) = comprobantes_import::dispatch(&args, legacy_import_module) {
        result
    } else if args.get(1).is_some_and(|command| command == "ctmovi40") {
        ctmovi40::run(&args)
    } else if ctfoes::matches(&args) {
        ctfoes::run(&args)
    } else if conciliacion::matches(&args) {
        conciliacion::run(&args)
    } else if (10..=14).contains(&args.len()) && args[1] == "conciliacion" && args[2] == "comparar"
    {
        contabilidad::conciliacion::ctconp04::comparar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            optional_path(&args, 10),
            optional_path(&args, 11),
            optional_path(&args, 12),
            &date_match_mode(&args, 13),
            io::stdout().lock(),
        )
    } else if args.len() >= 3 && args[1] == "conciliacion" && args[2] == "carga-inicial" {
        conciliacion::carga_inicial(&args)
    } else if args.len() >= 4
        && args[1] == "conciliacion"
        && args[2] == "estados"
        && args[3] == "movimientos"
    {
        conciliacion::movimientos_estado_cuenta(&args)
    } else if args.len() >= 4
        && args[1] == "conciliacion"
        && args[2] == "estados"
        && matches!(
            args[3].to_str(),
            Some(
                "agregar"
                    | "modificar"
                    | "eliminar"
                    | "consultar"
                    | "buscar"
                    | "relacion"
                    | "imprimir"
            )
        )
    {
        conciliacion::mantenimiento_estados_cuenta(&args)
    } else if args.len() >= 3 && args[1] == "conciliacion" && args[2] == "movimientos" {
        conciliacion::movimientos_contables(&args)
    } else if args.len() >= 3
        && args[1] == "conciliacion"
        && matches!(
            args[2].to_str(),
            Some(
                "control"
                    | "consultas"
                    | "reporte-documentos"
                    | "reportes"
                    | "definitivo"
                    | "transferir-pendientes"
                    | "desconciliar"
                    | "manuales"
            )
        )
    {
        conciliacion::estado_conciliacion(&args)
    } else if (8..=10).contains(&args.len()) && args[1] == "conciliacion" && args[2] == "acumular" {
        contabilidad::conciliacion::ctconp01::acumular(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            optional_path(&args, 8),
            optional_path(&args, 9),
            io::stdout().lock(),
        )
    } else if let Some(result) = tipo_cambio::ejecutar(&args) {
        result
    } else if args.len() == 4 && args[1] == "anexos" && args[2] == "tipos" && args[3] == "crear" {
        contabilidad::anexos::crear_tipos(io::stdout().lock())
    } else if args.len() == 5 && args[1] == "anexos" && args[2] == "tipos" && args[3] == "importar"
    {
        contabilidad::anexos::importar_tipos(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 5 && args[1] == "anexos" && args[2] == "personas" && args[3] == "listar"
    {
        contabilidad::anexos::listar_personas(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 5 && args[1] == "anexos" && args[2] == "contacto" && args[3] == "listar"
    {
        contabilidad::anexos::listar_contacto(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 5
        && args[1] == "anexos"
        && args[2] == "pensiones"
        && args[3] == "listar"
    {
        contabilidad::anexos::listar_pensiones(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 5
        && args[1] == "anexos"
        && args[2] == "prestadores"
        && args[3] == "listar"
    {
        contabilidad::anexos::listar_prestadores(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 23
        && args[1] == "anexos"
        && args[2] == "prestadores"
        && args[3] == "modificar"
    {
        let fields: [String; 16] =
            std::array::from_fn(|index| args[index + 7].to_string_lossy().into_owned());
        contabilidad::anexos::modificar_prestador(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &fields,
            io::stdout().lock(),
        )
    } else if args.len() == 12
        && args[1] == "anexos"
        && args[2] == "pensiones"
        && args[3] == "modificar"
    {
        contabilidad::anexos::modificar_pension(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 13
        && args[1] == "anexos"
        && args[2] == "contacto"
        && args[3] == "modificar"
    {
        contabilidad::anexos::modificar_contacto(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 16
        && args[1] == "anexos"
        && args[2] == "personas"
        && args[3] == "modificar"
    {
        contabilidad::anexos::modificar_persona(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            &args[14].to_string_lossy(),
            &args[15].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "subdiarios" && args[2] == "crear" {
        contabilidad::subdiarios::crear(io::stdout().lock())
    } else if args.len() == 4 && args[1] == "subdiarios" && args[2] == "importar" {
        contabilidad::subdiarios::importar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 4 && args[1] == "subdiarios" && args[2] == "importar-bancos" {
        contabilidad::subdiarios::importar_bancos(Path::new(&args[3]), io::stdout().lock())
    } else if (args.len() == 4 || args.len() == 5) && args[1] == "subdiarios" && args[2] == "listar"
    {
        contabilidad::subdiarios::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "subdiarios" && args[2] == "agregar" {
        contabilidad::subdiarios::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "subdiarios" && args[2] == "modificar" {
        contabilidad::subdiarios::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "subdiarios" && args[2] == "eliminar" {
        contabilidad::subdiarios::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "tipos-documento" && args[2] == "importar" {
        contabilidad::tipos_documento::importar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 3 && args[1] == "cthonp01" && args[2] == "inicializar" {
        contabilidad::cthonp01::inicializar(io::stdout().lock())
    } else if args.len() == 10 && args[1] == "cthonp01" && args[2] == "configurar" {
        contabilidad::cthonp01::configurar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "cthonp01" && args[2] == "eliminar" {
        contabilidad::cthonp01::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 7 || args.len() == 8) && args[1] == "cthonp01" && args[2] == "listar" {
        contabilidad::cthonp01::listar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args
                .get(7)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 4
        && args[1] == "cthonp01"
        && args[2] == "tarifas"
        && args[3] == "inicializar"
    {
        contabilidad::cthonp01::inicializar_tarifas(io::stdout().lock())
    } else if args.len() == 7
        && args[1] == "cthonp01"
        && args[2] == "tarifas"
        && args[3] == "importar"
    {
        contabilidad::cthonp01::importar_tarifas(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 5
        && args[1] == "cthonp01"
        && args[2] == "tarifas"
        && args[3] == "listar"
    {
        contabilidad::cthonp01::listar_tarifas(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 7
        && args[1] == "cthonp01"
        && args[2] == "tarifas"
        && args[3] == "consultar"
    {
        contabilidad::cthonp01::consultar_tarifa(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && args[1] == "cthonp01"
        && args[2] == "tarifas"
        && args[3] == "agregar"
    {
        contabilidad::cthonp01::agregar_tarifa(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            io::stdout().lock(),
        )
    } else if args.len() == 10
        && args[1] == "cthonp01"
        && args[2] == "tarifas"
        && args[3] == "modificar"
    {
        contabilidad::cthonp01::modificar_tarifa(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "cthonp01"
        && args[2] == "tarifas"
        && args[3] == "eliminar"
    {
        contabilidad::cthonp01::eliminar_tarifa(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "honorarios" && args[2] == "inicializar" {
        contabilidad::honorarios::inicializar(io::stdout().lock())
    } else if args.len() == 4
        && args[1] == "honorarios"
        && args[2] == "afpnet"
        && args[3] == "inicializar"
    {
        contabilidad::ctcuafp01::inicializar(io::stdout().lock())
    } else if args.len() == 5
        && args[1] == "honorarios"
        && args[2] == "afpnet"
        && args[3] == "listar"
    {
        contabilidad::ctcuafp01::listar(Path::new(&args[4]), None, io::stdout().lock())
    } else if args.len() == 6
        && args[1] == "honorarios"
        && args[2] == "afpnet"
        && args[3] == "listar"
    {
        contabilidad::ctcuafp01::listar(
            Path::new(&args[4]),
            Some(&args[5].to_string_lossy()),
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "honorarios"
        && args[2] == "afpnet"
        && args[3] == "consultar"
    {
        contabilidad::ctcuafp01::consultar(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6
        && args[1] == "honorarios"
        && args[2] == "afpnet"
        && args[3] == "agregar"
    {
        contabilidad::ctcuafp01::agregar(
            Path::new(&args[4]),
            Path::new(&args[5]),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && args[1] == "honorarios"
        && args[2] == "afpnet"
        && args[3] == "modificar"
    {
        contabilidad::ctcuafp01::modificar(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            Path::new(&args[7]),
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "honorarios"
        && args[2] == "afpnet"
        && args[3] == "eliminar"
    {
        contabilidad::ctcuafp01::eliminar(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && args[1] == "honorarios"
        && args[2] == "afpnet"
        && args[3] == "generar"
    {
        contabilidad::ctcuafp01::generar(
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            Path::new(&args[7]),
            io::stdout().lock(),
        )
    } else if args.len() == 4
        && args[1] == "honorarios"
        && args[2] == "plame"
        && args[3] == "inicializar"
    {
        contabilidad::honorarios_plame::inicializar(io::stdout().lock())
    } else if args.len() == 8
        && args[1] == "honorarios"
        && args[2] == "plame"
        && args[3] == "generar"
    {
        contabilidad::honorarios_plame::generar(
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            Path::new(&args[7]),
            io::stdout().lock(),
        )
    } else if args.len() == 10
        && args[1] == "honorarios"
        && args[2] == "plame"
        && args[3] == "candidatos"
    {
        contabilidad::cthono04::candidatos(
            &args[4].to_string_lossy(),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            io::stdout().lock(),
        )
    } else if args.len() == 5
        && args[1] == "honorarios"
        && args[2] == "plame"
        && args[3] == "listar"
    {
        contabilidad::honorarios_plame::listar(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 7
        && args[1] == "honorarios"
        && args[2] == "plame"
        && args[3] == "consultar"
    {
        contabilidad::honorarios_plame::consultar(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6
        && args[1] == "honorarios"
        && args[2] == "plame"
        && args[3] == "agregar"
    {
        contabilidad::honorarios_plame::agregar(
            Path::new(&args[4]),
            Path::new(&args[5]),
            io::stdout().lock(),
        )
    } else if args.len() == 11
        && args[1] == "honorarios"
        && args[2] == "plame"
        && args[3] == "modificar"
    {
        contabilidad::honorarios_plame::modificar(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            Path::new(&args[10]),
            io::stdout().lock(),
        )
    } else if args.len() == 10
        && args[1] == "honorarios"
        && args[2] == "plame"
        && args[3] == "eliminar"
    {
        contabilidad::honorarios_plame::eliminar(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && args[1] == "honorarios"
        && args[2] == "plame"
        && args[3] == "modificar-proveedor"
    {
        contabilidad::honorarios_plame::modificar_proveedor(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            Path::new(&args[7]),
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "honorarios"
        && args[2] == "plame"
        && args[3] == "eliminar-proveedor"
    {
        contabilidad::honorarios_plame::eliminar_proveedor(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 4
        && args[1] == "honorarios"
        && args[2] == "tarifas"
        && args[3] == "inicializar"
    {
        contabilidad::honorarios_pensiones::inicializar_tarifas(io::stdout().lock())
    } else if args.len() == 7
        && args[1] == "honorarios"
        && args[2] == "tarifas"
        && args[3] == "importar"
    {
        contabilidad::honorarios_pensiones::importar_tarifas(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 5
        && args[1] == "honorarios"
        && args[2] == "tarifas"
        && args[3] == "listar"
    {
        contabilidad::honorarios_pensiones::listar_tarifas(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 7
        && args[1] == "honorarios"
        && args[2] == "tarifas"
        && args[3] == "consultar"
    {
        contabilidad::honorarios_pensiones::consultar_tarifa(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && args[1] == "honorarios"
        && args[2] == "tarifas"
        && args[3] == "agregar"
    {
        contabilidad::honorarios_pensiones::agregar_tarifa(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            io::stdout().lock(),
        )
    } else if args.len() == 10
        && args[1] == "honorarios"
        && args[2] == "tarifas"
        && args[3] == "modificar"
    {
        contabilidad::honorarios_pensiones::modificar_tarifa(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "honorarios"
        && args[2] == "tarifas"
        && args[3] == "eliminar"
    {
        contabilidad::honorarios_pensiones::eliminar_tarifa(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "cthono01" && args[2] == "aplicar-equivalencias" {
        ejecutar_equivalencias_honorarios(&args)
    } else if args.len() == 8 && args[1] == "cthono01" && args[2] == "generar" {
        contabilidad::cthono01::generar(
            &args[3].to_string_lossy(),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "ctrhon01" && args[2] == "consultar" {
        contabilidad::ctrhon01::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "cthono02" && args[2] == "listar" {
        contabilidad::cthono02::listar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "cthono02" && args[2] == "consultar" {
        contabilidad::cthono02::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 11 && args[1] == "cthono02" && args[2] == "modificar" {
        contabilidad::cthono02::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            Path::new(&args[10]),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "cthono03" && args[2] == "consultar" {
        contabilidad::cthono03::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 11 && args[1] == "cthono03" && args[2] == "modificar" {
        contabilidad::cthono03::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            Path::new(&args[10]),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "cthono04" && args[2] == "generar" {
        contabilidad::cthono04::generar(
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "cthono04" && args[2] == "candidatos" {
        contabilidad::cthono04::candidatos(
            &args[3].to_string_lossy(),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "ctcuar01" && args[2] == "inicializar" {
        contabilidad::ctcuar01::inicializar(io::stdout().lock())
    } else if args.len() == 4 && args[1] == "ctcuar01" && args[2] == "listar" {
        contabilidad::ctcuar01::listar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 6 && args[1] == "ctcuar01" && args[2] == "consultar" {
        contabilidad::ctcuar01::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctcuar01" && args[2] == "agregar" {
        contabilidad::ctcuar01::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        )
    } else if args.len() == 10 && args[1] == "ctcuar01" && args[2] == "modificar" {
        contabilidad::ctcuar01::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            Path::new(&args[9]),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctcuar01" && args[2] == "modificar-proveedor" {
        contabilidad::ctcuar01::modificar_proveedor(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctcuar01" && args[2] == "eliminar" {
        contabilidad::ctcuar01::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "ctcuar01" && args[2] == "eliminar-proveedor" {
        contabilidad::ctcuar01::eliminar_proveedor(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctcuar01" && args[2] == "generar" {
        contabilidad::ctcuar01::generar(
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if (args.len() == 10 || args.len() == 11)
        && args[1] == "ctmovi10"
        && args[2] == "generar"
    {
        let exchange_rates_path = args
            .get(10)
            .filter(|path| path.to_string_lossy() != "-")
            .map(|path| Path::new(path));
        contabilidad::ctmovi10::generar_con_conversion(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            exchange_rates_path,
            io::stdout().lock(),
        )
    } else if args.len() == 12 && args[1] == "ctmovi57" && args[2] == "generar" {
        contabilidad::ctmovi57::generar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            io::stdout().lock(),
        )
    } else if args.len() == 12 && args[1] == "honorarios" && args[2] == "generar-pensiones" {
        contabilidad::honorarios_pensiones::generar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            io::stdout().lock(),
        )
    } else if (args.len() == 10 || args.len() == 11)
        && args[1] == "honorarios"
        && args[2] == "generar"
    {
        let exchange_rates_path = args
            .get(10)
            .filter(|path| path.to_string_lossy() != "-")
            .map(|path| Path::new(path));
        contabilidad::honorarios::generar_con_conversion(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            exchange_rates_path,
            io::stdout().lock(),
        )
    } else if args.len() == 10 && args[1] == "honorarios" && args[2] == "configurar" {
        contabilidad::honorarios::configurar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "honorarios" && args[2] == "eliminar" {
        contabilidad::honorarios::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 7 || args.len() == 8) && args[1] == "honorarios" && args[2] == "listar"
    {
        contabilidad::honorarios::listar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args
                .get(7)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 5
        && is_payment_program_command(&args)
        && args[2] == "medios"
        && args[3] == "importar"
    {
        contabilidad::cppagp01::importar_metodos(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 5 && is_payment_program_command(&args) && args[2] == "importar" {
        contabilidad::cppagp01::importar(
            Path::new(&args[4]),
            &args[3].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 4 || args.len() == 5)
        && is_payment_program_command(&args)
        && args[2] == "listar"
    {
        contabilidad::cppagp01::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 11 && is_payment_program_command(&args) && args[2] == "configurar" {
        contabilidad::cppagp01::configurar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            Path::new(&args[10]),
            io::stdout().lock(),
        )
    } else if args.len() == 5
        && args[1] == "conciliacion"
        && args[2] == "rubros"
        && args[3] == "importar"
    {
        contabilidad::conciliacion::importar_rubros(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 6 && args[1] == "ctcheq07" && args[2] == "sincronizar" {
        contabilidad::ctcheq07::sincronizar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctcheq07" && args[2] == "eliminar-sincronizado" {
        contabilidad::ctcheq07::eliminar_sincronizado(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
        )
    } else if args.len() == 7 && args[1] == "ctcheq07" && args[2] == "importar-sincronizado" {
        contabilidad::ctcheq07::importar_sincronizado(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
        )
    } else if args.len() == 17 && args[1] == "ctcheq07" && args[2] == "agregar-sincronizado" {
        ejecutar_cambio_cuenta_banco_sincronizado(&args, true)
    } else if args.len() == 17 && args[1] == "ctcheq07" && args[2] == "modificar-sincronizado" {
        ejecutar_cambio_cuenta_banco_sincronizado(&args, false)
    } else if args.len() == 3 && is_bank_accounts_command(&args) && args[2] == "crear" {
        contabilidad::ctcheq07::crear(io::stdout().lock())
    } else if args.len() == 4 && is_bank_accounts_command(&args) && args[2] == "importar" {
        contabilidad::ctcheq07::importar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 8
        && is_bank_accounts_command(&args)
        && args[2] == "aplicar-equivalencias"
    {
        ejecutar_equivalencias_cuentas_bancos(&args)
    } else if (args.len() == 4 || args.len() == 5)
        && is_bank_accounts_command(&args)
        && args[2] == "listar"
    {
        contabilidad::ctcheq07::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 14 && is_bank_accounts_command(&args) && args[2] == "agregar" {
        contabilidad::ctcheq07::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 14 && is_bank_accounts_command(&args) && args[2] == "modificar" {
        contabilidad::ctcheq07::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && is_bank_accounts_command(&args) && args[2] == "eliminar" {
        contabilidad::ctcheq07::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 5 || args.len() == 6)
        && args[1] == "anexos"
        && args[2] == "tipos"
        && args[3] == "listar"
    {
        contabilidad::anexos::listar_tipos(
            Path::new(&args[4]),
            &args
                .get(5)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "anexos" && args[2] == "tipos" && args[3] == "agregar" {
        contabilidad::anexos::agregar_tipo(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "ctanex01" && args[2] == "plantilla-carga" {
        contabilidad::ctanex01::plantilla_carga(io::stdout().lock())
    } else if args.len() == 7 && args[1] == "ctanex01" && args[2] == "importar-csv" {
        contabilidad::ctanex01::importar_carga(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "ctanex03" && args[2] == "agregar" {
        contabilidad::ctanex03::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctanex06" {
        contabilidad::ctanex06::emitir(
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 7 || args.len() == 8) && args[1] == "ctanex07" && args[2] == "cargar" {
        let encoding = args
            .get(7)
            .map(|value| value.to_string_lossy())
            .unwrap_or_else(|| "cp1252".into());
        contabilidad::ctanex07::cargar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &encoding,
            io::stdout().lock(),
        )
    } else if args.len() == 6
        && args[1] == "ctanex07"
        && (args[2] == "cargar" || args[2] == "cargar-csv")
    {
        contabilidad::ctanex07::cargar_csv(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "ctanex08" && args[2] == "plantilla" {
        contabilidad::ctanex08::plantilla(io::stdout().lock())
    } else if args.len() == 6 && args[1] == "ctanex08" && args[2] == "validar" {
        contabilidad::ctanex08::validar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctanex08" && args[2] == "importar" {
        contabilidad::ctanex08::importar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if (args.len() == 5
        || (args.len() == 7
            && matches!(
                args[5].to_string_lossy().as_ref(),
                "--complementary" | "--pension-profile"
            ))
        || (args.len() == 9 && args[5] == "--complementary" && args[7] == "--pension-profile"))
        && args[1] == "anexos"
        && args[2] == "importar"
    {
        let complementary = if args.len() >= 7 && args[5] == "--complementary" {
            Some(Path::new(&args[6]))
        } else {
            None
        };
        let pension_profile = if args.len() == 7 && args[5] == "--pension-profile" {
            Some(Path::new(&args[6]))
        } else if args.len() == 9 {
            Some(Path::new(&args[8]))
        } else {
            None
        };
        contabilidad::anexos::importar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            complementary,
            pension_profile,
            io::stdout().lock(),
        )
    } else if (args.len() == 5 || args.len() == 6) && args[1] == "anexos" && args[2] == "listar" {
        contabilidad::anexos::listar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args
                .get(5)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 12 && args[1] == "anexos" && args[2] == "agregar" {
        contabilidad::anexos::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 13 && args[1] == "anexos" && args[2] == "modificar" {
        contabilidad::anexos::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "anexos" && args[2] == "eliminar" {
        contabilidad::anexos::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 13 && args[1] == "ctutil07" && args[2] == "preparar" {
        contabilidad::ctutil07::preparar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            &args[9].to_string_lossy(),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            io::stdout().lock(),
        )
    } else if matches!(args.len(), 15 | 16)
        && args[1] == "ctutil07"
        && args[2] == "cargar-transferencia"
    {
        cargar_transferencia_ctutil07(&args)
    } else if args.len() == 9 && args[1] == "ctinte03" && args[2] == "consolidar" {
        contabilidad::ctinte03::consolidar(
            &args[3].to_string_lossy(),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            io::stdout().lock(),
        )
    } else if args.len() == 10 && args[1] == "ctinte04" && args[2] == "consolidar" {
        contabilidad::ctinte04::consolidar(
            &args[3].to_string_lossy(),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "ctutil22" && args[2] == "plantilla" {
        contabilidad::ctutil22::plantilla(io::stdout().lock())
    } else if matches!(args.len(), 6 | 7) && args[1] == "ctutil22" && args[2] == "listar" {
        contabilidad::ctutil22::listar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            args.get(6).map(|value| value.to_string_lossy()).as_deref(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctutil22" && args[2] == "consultar" {
        contabilidad::ctutil22::consultar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctutil22" && args[2] == "agregar" {
        contabilidad::ctutil22::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctutil22" && args[2] == "modificar" {
        contabilidad::ctutil22::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctutil22" && args[2] == "eliminar" {
        contabilidad::ctutil22::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "ctutil50" && args[2] == "plantilla" {
        contabilidad::ctutil50::plantilla(io::stdout().lock())
    } else if args.len() == 7 && args[1] == "ctutil50" && args[2] == "extraer-csv" {
        let group = args[4].to_string_lossy();
        let key_column = args[5].to_string_lossy();
        let account_fields = args[6]
            .to_string_lossy()
            .split(',')
            .map(str::to_owned)
            .collect::<Vec<_>>();
        contabilidad::ctutil50::extraer_csv(
            Path::new(&args[3]),
            &group,
            &key_column,
            &account_fields,
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctutil50" && args[2] == "revisar" {
        contabilidad::ctutil50::revisar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctutil50" && args[2] == "actualizar" {
        contabilidad::ctutil50::actualizar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 10 && args[1] == "ctutil50" && args[2] == "aplicar-csv" {
        contabilidad::ctutil50::aplicar_csv(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "ctutil10" && args[2] == "tablas-plantilla" {
        contabilidad::ctutil10::tablas_plantilla(io::stdout().lock())
    } else if args.len() == 8 && args[1] == "ctutil10" && args[2] == "validar" {
        contabilidad::ctutil10::validar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctutil10" && args[2] == "aplicar" {
        contabilidad::ctutil10::aplicar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "ctutil60" && args[2] == "plantilla" {
        contabilidad::ctutil60::plantilla(io::stdout().lock())
    } else if args.len() == 3 && args[1] == "ctutil60" && args[2] == "tablas-plantilla" {
        contabilidad::ctutil60::tablas_plantilla(io::stdout().lock())
    } else if args.len() == 3 && args[1] == "ctutil60" && args[2] == "equivalencias-plantilla" {
        contabilidad::ctutil60::equivalencias_plantilla(io::stdout().lock())
    } else if args.len() == 7 && args[1] == "ctutil60" && args[2] == "extraer-csv" {
        let source_table = args[4].to_string_lossy();
        let key_columns = args[5]
            .to_string_lossy()
            .split(',')
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let account_fields = args[6]
            .to_string_lossy()
            .split(',')
            .map(str::to_owned)
            .collect::<Vec<_>>();
        contabilidad::ctutil60::extraer_csv(
            Path::new(&args[3]),
            &source_table,
            &key_columns,
            &account_fields,
            io::stdout().lock(),
        )
    } else if args.len() >= 5 && args[1] == "ctutil60" && args[2] == "verificar" {
        let references_paths = args[3..args.len() - 1]
            .iter()
            .map(|path| Path::new(path))
            .collect::<Vec<_>>();
        contabilidad::ctutil60::verificar(
            &references_paths,
            Path::new(&args[args.len() - 1]),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctutil60" && args[2] == "homologar" {
        contabilidad::ctutil60::homologar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "ctutil30" && args[2] == "plantilla" {
        contabilidad::ctutil30::plantilla(io::stdout().lock())
    } else if args.len() == 16 && args[1] == "ctutil30" && args[2] == "validar" {
        contabilidad::ctutil30::validar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            &args[12].to_string_lossy(),
            optional_path(&args, 13),
            optional_path(&args, 14),
            optional_path(&args, 15),
            io::stdout().lock(),
        )
    } else if args.len() == 17 && args[1] == "ctutil30" && args[2] == "generar" {
        contabilidad::ctutil30::generar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            optional_path(&args, 14),
            optional_path(&args, 15),
            optional_path(&args, 16),
            io::stdout().lock(),
        )
    } else if args.len() == 18 && args[1] == "ctutil30" && args[2] == "generar-por-moneda" {
        contabilidad::ctutil30::generar_por_moneda(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            &args[12].to_string_lossy(),
            Path::new(&args[13]),
            Path::new(&args[14]),
            optional_path(&args, 15),
            optional_path(&args, 16),
            optional_path(&args, 17),
            io::stdout().lock(),
        )
    } else if args.len() == 27 && args[1] == "ctutil30" && args[2] == "generar-registrar" {
        contabilidad::ctutil30::generar_y_registrar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            Path::new(&args[13]),
            Path::new(&args[14]),
            Path::new(&args[15]),
            &args[16].to_string_lossy(),
            &args[17].to_string_lossy(),
            optional_path(&args, 18),
            optional_path(&args, 19),
            optional_path(&args, 20),
            optional_path(&args, 21),
            optional_path(&args, 22),
            optional_path(&args, 23),
            Path::new(&args[24]),
            Path::new(&args[25]),
            Path::new(&args[26]),
            io::stdout().lock(),
        )
    } else if args.len() == 26 && args[1] == "ctutil30" && args[2] == "generar-registrar-por-moneda"
    {
        contabilidad::ctutil30::generar_y_registrar_por_moneda(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            Path::new(&args[13]),
            Path::new(&args[14]),
            Path::new(&args[15]),
            &args[16].to_string_lossy(),
            optional_path(&args, 17),
            optional_path(&args, 18),
            optional_path(&args, 19),
            optional_path(&args, 20),
            optional_path(&args, 21),
            optional_path(&args, 22),
            Path::new(&args[23]),
            Path::new(&args[24]),
            Path::new(&args[25]),
            io::stdout().lock(),
        )
    } else if matches!(args.len(), 12 | 13 | 16)
        && args[1] == "asientos-apertura"
        && args[2] == "validar"
        && (args.len() != 16 || args[13] == "--references")
    {
        contabilidad::asientos_apertura::validar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            &args[11].to_string_lossy(),
            optional_path(&args, 12),
            (args.len() == 16)
                .then(|| optional_path(&args, 14))
                .flatten(),
            (args.len() == 16)
                .then(|| optional_path(&args, 15))
                .flatten(),
            io::stdout().lock(),
        )
    } else if matches!(args.len(), 13 | 14 | 17)
        && args[1] == "asientos-apertura"
        && args[2] == "generar"
        && (args.len() != 17 || args[14] == "--references")
        && args
            .iter()
            .position(|argument| argument == "--references")
            .map_or(true, |index| index == 14 && args.len() == index + 3)
    {
        let references = args.iter().position(|argument| argument == "--references");
        let cost_centers = args.get(13).and_then(|_| optional_path(&args, 13));
        let annexes = references.and_then(|index| optional_path(&args, index + 1));
        let document_types = references.and_then(|index| optional_path(&args, index + 2));
        contabilidad::asientos_apertura::generar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            cost_centers,
            annexes,
            document_types,
            io::stdout().lock(),
        )
    } else if args.len() == 25
        && args[1] == "asientos-apertura"
        && args[2] == "generar-registrar-por-moneda"
    {
        contabilidad::asientos_apertura::generar_y_registrar_por_moneda(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            Path::new(&args[13]),
            Path::new(&args[14]),
            &args[15].to_string_lossy(),
            optional_path(&args, 16),
            optional_path(&args, 17),
            optional_path(&args, 18),
            optional_path(&args, 19),
            optional_path(&args, 20),
            optional_path(&args, 21),
            Path::new(&args[22]),
            Path::new(&args[23]),
            Path::new(&args[24]),
            io::stdout().lock(),
        )
    } else if args.len() == 17 && args[1] == "asientos-apertura" && args[2] == "generar-por-moneda"
    {
        contabilidad::asientos_apertura::generar_por_moneda(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            &args[11].to_string_lossy(),
            Path::new(&args[12]),
            Path::new(&args[13]),
            optional_path(&args, 14),
            optional_path(&args, 15),
            optional_path(&args, 16),
            io::stdout().lock(),
        )
    } else if args.len() == 26 && args[1] == "asientos-apertura" && args[2] == "generar-registrar" {
        contabilidad::asientos_apertura::generar_y_registrar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            Path::new(&args[13]),
            Path::new(&args[14]),
            &args[15].to_string_lossy(),
            &args[16].to_string_lossy(),
            optional_path(&args, 17),
            optional_path(&args, 18),
            optional_path(&args, 19),
            optional_path(&args, 20),
            optional_path(&args, 21),
            optional_path(&args, 22),
            Path::new(&args[23]),
            Path::new(&args[24]),
            Path::new(&args[25]),
            io::stdout().lock(),
        )
    } else if args.len() >= 3 && args[1] == "ctaju01" {
        emitir_ctaju01(&args)
    } else if args.len() >= 3 && args[1] == "ctaju04" {
        emitir_ctaju04(&args)
    } else if args.len() >= 3 && args[1] == "ctind01" {
        emitir_ctind01(&args)
    } else if args.len() >= 3 && matches!(args[1].to_str(), Some("ctfact" | "ctfact01")) {
        emitir_ctfact(&args)
    } else if args.len() == 8 && args[1] == "asientos-fasb52" && args[2] == "aplicar-equivalencias"
    {
        ejecutar_equivalencias_fasb52(&args)
    } else if args.len() >= 3
        && args[1] == "asientos-fasb52"
        && matches!(
            args[2].to_str(),
            Some(
                "crear"
                    | "listar"
                    | "consultar"
                    | "agregar"
                    | "modificar"
                    | "eliminar"
                    | "importar"
            )
        )
    {
        contabilidad::asientos_fasb52::run_configuration(
            &args,
            contabilidad::asientos_fasb52::CONFIGURATION_USAGE,
        )
    } else if (args.len() == 10 || args.len() == 13)
        && matches!(args[1].to_str(), Some("asientos-fasb52" | "ctfasb01"))
        && args[2] == "calcular"
        && (args.len() != 13 || args[10] == "--references")
    {
        let references = (args.len() == 13).then_some(10);
        contabilidad::ctfasb01::calcular(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            &args[9].to_string_lossy(),
            references.and_then(|index| optional_path(&args, index + 1)),
            references.and_then(|index| optional_path(&args, index + 2)),
            io::stdout().lock(),
        )
    } else if (args.len() == 13 || args.len() == 16)
        && matches!(args[1].to_str(), Some("asientos-fasb52" | "ctfasb04"))
        && args[2] == "generar-registrar"
        && (args.len() != 16 || args[13] == "--references")
    {
        let references = (args.len() == 16).then_some(13);
        contabilidad::ctfasb04::generar_y_registrar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            &args[10].to_string_lossy(),
            references.and_then(|index| optional_path(&args, index + 1)),
            references.and_then(|index| optional_path(&args, index + 2)),
            Path::new(&args[11]),
            Path::new(&args[12]),
            io::stdout().lock(),
        )
    } else if (args.len() == 12 || args.len() == 15)
        && matches!(args[1].to_str(), Some("asientos-fasb52" | "ctfasb04"))
        && args[2] == "generar-asiento"
        && (args.len() != 15 || args[12] == "--references")
    {
        let references = (args.len() == 15).then_some(12);
        contabilidad::ctfasb04::generar_asiento(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            &args[10].to_string_lossy(),
            references.and_then(|index| optional_path(&args, index + 1)),
            references.and_then(|index| optional_path(&args, index + 2)),
            Path::new(&args[11]),
            io::stdout().lock(),
        )
    } else if (args.len() == 6 || args.len() == 7)
        && matches!(args[1].to_str(), Some("asientos-cierre" | "ctcier01"))
        && args[2] == "importar"
    {
        contabilidad::ctcier01::importar(
            &args[3].to_string_lossy(),
            Path::new(&args[4]),
            Path::new(&args[5]),
            args.get(6).map(|path| Path::new(path)),
            io::stdout().lock(),
        )
    } else if (args.len() == 4 || args.len() == 5)
        && matches!(args[1].to_str(), Some("asientos-cierre" | "ctcier01"))
        && args[2] == "listar"
    {
        contabilidad::ctcier01::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctcier01" && args[2] == "consultar" {
        contabilidad::ctcier02::emitir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctcier01" && args[2] == "buscar" {
        contabilidad::ctcier01::listar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5
        && matches!(args[1].to_str(), Some("asientos-cierre" | "ctcier02"))
        && args[2] == "emitir"
    {
        contabilidad::ctcier02::emitir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() >= 11
        && matches!(args[1].to_str(), Some("asientos-cierre" | "ctmovi99"))
        && args[2] == "generar"
    {
        (|| {
            let mut option_index = 11;
            let mut cost_centers = None;
            if args
                .get(option_index)
                .is_some_and(|argument| argument != "--references" && argument != "--opening-entry")
            {
                cost_centers = optional_path(&args, option_index);
                option_index += 1;
            }
            let mut references = None;
            let mut opening_entries = Vec::new();
            while option_index < args.len() {
                match args[option_index].to_str() {
                    Some("--references") => {
                        if references.is_some() || option_index + 2 >= args.len() {
                            return Err(
                                "--references requires ANNEXES and DOCUMENT_TYPES once".into()
                            );
                        }
                        references = Some(option_index);
                        option_index += 3;
                    }
                    Some("--opening-entry") => {
                        if option_index + 4 >= args.len() {
                            return Err(
                                "--opening-entry requires NEXT_YEAR_JOURNAL DATE SUBJOURNAL VOUCHER"
                                    .into(),
                            );
                        }
                        opening_entries.push(contabilidad::ctmovi99::OpeningEntryRequest {
                            journal: PathBuf::from(&args[option_index + 1]),
                            date: args[option_index + 2].to_string_lossy().into_owned(),
                            subjournal: args[option_index + 3].to_string_lossy().into_owned(),
                            voucher: args[option_index + 4].to_string_lossy().into_owned(),
                        });
                        option_index += 5;
                    }
                    _ => return Err("invalid asientos-cierre generar options".into()),
                }
            }
            contabilidad::ctmovi99::generar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                &args[9].to_string_lossy(),
                &args[10].to_string_lossy(),
                cost_centers,
                references.and_then(|index| optional_path(&args, index + 1)),
                references.and_then(|index| optional_path(&args, index + 2)),
                &opening_entries,
                io::stdout().lock(),
            )
        })()
    } else if args.len() >= 15 && args[1] == "asientos-cierre" && args[2] == "registrar-generado" {
        (|| {
            let mut option_index = 15;
            let mut cost_centers = None;
            if args
                .get(option_index)
                .is_some_and(|argument| argument != "--references" && argument != "--opening-entry")
            {
                cost_centers = optional_path(&args, option_index);
                option_index += 1;
            }
            let mut references = None;
            let mut opening_entries = Vec::new();
            while option_index < args.len() {
                match args[option_index].to_str() {
                    Some("--references") => {
                        if references.is_some() || option_index + 2 >= args.len() {
                            return Err(
                                "--references requires ANNEXES and DOCUMENT_TYPES once".into()
                            );
                        }
                        references = Some(option_index);
                        option_index += 3;
                    }
                    Some("--opening-entry") => {
                        if option_index + 4 >= args.len() {
                            return Err("--opening-entry requires NEXT_YEAR_JOURNAL DATE SUBJOURNAL VOUCHER".into());
                        }
                        opening_entries.push(contabilidad::ctmovi99::OpeningEntryRequest {
                            journal: PathBuf::from(&args[option_index + 1]),
                            date: args[option_index + 2].to_string_lossy().into_owned(),
                            subjournal: args[option_index + 3].to_string_lossy().into_owned(),
                            voucher: args[option_index + 4].to_string_lossy().into_owned(),
                        });
                        option_index += 5;
                    }
                    _ => return Err(ASIENTOS_CIERRE_REGISTRAR_GENERADO_USAGE.into()),
                }
            }
            contabilidad::ctmovi99::registrar_generado(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                &args[10].to_string_lossy(),
                &args[11].to_string_lossy(),
                Path::new(&args[12]),
                Path::new(&args[13]),
                Path::new(&args[14]),
                cost_centers,
                references.and_then(|index| optional_path(&args, index + 1)),
                references.and_then(|index| optional_path(&args, index + 2)),
                &opening_entries,
                io::stdout().lock(),
            )
        })()
    } else if args.len() >= 14 && args[1] == "asientos-cierre" && args[2] == "generar-registrar" {
        (|| {
            let mut option_index = 14;
            let mut cost_centers = None;
            if args
                .get(option_index)
                .is_some_and(|argument| argument != "--references" && argument != "--opening-entry")
            {
                cost_centers = optional_path(&args, option_index);
                option_index += 1;
            }
            let mut references = None;
            let mut opening_entries = Vec::new();
            while option_index < args.len() {
                match args[option_index].to_str() {
                    Some("--references") => {
                        if references.is_some() || option_index + 2 >= args.len() {
                            return Err(
                                "--references requires ANNEXES and DOCUMENT_TYPES once".into()
                            );
                        }
                        references = Some(option_index);
                        option_index += 3;
                    }
                    Some("--opening-entry") => {
                        if option_index + 4 >= args.len() {
                            return Err("--opening-entry requires NEXT_YEAR_JOURNAL DATE SUBJOURNAL VOUCHER".into());
                        }
                        opening_entries.push(contabilidad::ctmovi99::OpeningEntryRequest {
                            journal: PathBuf::from(&args[option_index + 1]),
                            date: args[option_index + 2].to_string_lossy().into_owned(),
                            subjournal: args[option_index + 3].to_string_lossy().into_owned(),
                            voucher: args[option_index + 4].to_string_lossy().into_owned(),
                        });
                        option_index += 5;
                    }
                    _ => return Err(ASIENTOS_CIERRE_GENERAR_REGISTRAR_USAGE.into()),
                }
            }
            contabilidad::ctmovi99::generar_y_registrar(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                &args[9].to_string_lossy(),
                &args[10].to_string_lossy(),
                Path::new(&args[11]),
                Path::new(&args[12]),
                Path::new(&args[13]),
                cost_centers,
                references.and_then(|index| optional_path(&args, index + 1)),
                references.and_then(|index| optional_path(&args, index + 2)),
                &opening_entries,
                io::stdout().lock(),
            )
        })()
    } else if args.len() >= 14 && args[1] == "asientos-cierre" && args[2] == "registrar-manual" {
        (|| {
            let mut option_index = 14;
            let mut cost_centers = None;
            if args
                .get(option_index)
                .is_some_and(|argument| argument != "--references")
            {
                cost_centers = optional_path(&args, option_index);
                option_index += 1;
            }
            let mut references = None;
            if option_index < args.len() {
                if args[option_index] != "--references" || option_index + 2 >= args.len() {
                    return Err(ASIENTOS_CIERRE_REGISTRAR_MANUAL_USAGE.into());
                }
                references = Some(option_index);
                option_index += 3;
            }
            if option_index != args.len() {
                return Err(ASIENTOS_CIERRE_REGISTRAR_MANUAL_USAGE.into());
            }
            contabilidad::ctmovi99::registrar_manual(
                Path::new(&args[3]),
                Path::new(&args[4]),
                Path::new(&args[5]),
                Path::new(&args[6]),
                Path::new(&args[7]),
                Path::new(&args[8]),
                Path::new(&args[9]),
                &args[10].to_string_lossy(),
                Path::new(&args[11]),
                Path::new(&args[12]),
                Path::new(&args[13]),
                cost_centers,
                references.and_then(|index| optional_path(&args, index + 1)),
                references.and_then(|index| optional_path(&args, index + 2)),
                io::stdout().lock(),
            )
        })()
    } else if matches!(args.len(), 9 | 10 | 12 | 13)
        && args[1] == "asientos-cierre"
        && args[2] == "verificar-saldos"
        && (args.len() != 12 || args[9] == "--references")
        && (args.len() != 13 || args[10] == "--references")
    {
        let references = args.iter().position(|argument| argument == "--references");
        let cost_centers = matches!(args.len(), 10 | 13)
            .then(|| optional_path(&args, 9))
            .flatten();
        contabilidad::ctmovi99::verificar_saldos(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            &args[8].to_string_lossy(),
            cost_centers,
            references.and_then(|index| optional_path(&args, index + 1)),
            references.and_then(|index| optional_path(&args, index + 2)),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && args[1] == "asientos-diferencia-cambio"
        && args[2] == "aplicar-equivalencias"
    {
        ejecutar_equivalencias_diferencia_cambio(&args)
    } else if args.len() == 3 && args[1] == "asientos-diferencia-cambio" && args[2] == "crear" {
        contabilidad::asientos_diferencia_cambio::crear(io::stdout().lock())
    } else if args.len() == 4 && args[1] == "asientos-diferencia-cambio" && args[2] == "listar" {
        contabilidad::asientos_diferencia_cambio::listar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 5 && args[1] == "asientos-diferencia-cambio" && args[2] == "consultar" {
        contabilidad::asientos_diferencia_cambio::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "asientos-diferencia-cambio" && args[2] == "agregar" {
        contabilidad::asientos_diferencia_cambio::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "asientos-diferencia-cambio" && args[2] == "modificar" {
        contabilidad::asientos_diferencia_cambio::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "asientos-diferencia-cambio" && args[2] == "eliminar" {
        contabilidad::asientos_diferencia_cambio::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "asientos-diferencia-cambio" && args[2] == "importar" {
        contabilidad::asientos_diferencia_cambio::importar(Path::new(&args[3]), io::stdout().lock())
    } else if matches!(args.len(), 10 | 11 | 13 | 14)
        && (args[1] == "asientos-diferencia-cambio" || args[1] == "ctregu01")
        && args[2] == "generar-diferencia"
        && (args.len() != 13 || args[10] == "--references")
        && (args.len() != 14 || args[11] == "--references")
    {
        let cost_centers = match args.len() {
            11 | 14 => optional_path(&args, 10),
            _ => None,
        };
        let references = match args.len() {
            13 => Some(10),
            14 => Some(11),
            _ => None,
        };
        let generate = if args[1] == "ctregu01" {
            contabilidad::ctregu01::generar_diferencia
        } else {
            contabilidad::asientos_diferencia_cambio::generar_diferencia
        };
        generate(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            &args[9].to_string_lossy(),
            cost_centers,
            references.and_then(|index| optional_path(&args, index + 1)),
            references.and_then(|index| optional_path(&args, index + 2)),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctregu02" && args[2] == "consultar" {
        contabilidad::ctregu02::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctregu02" && args[2] == "eliminar" {
        contabilidad::ctregu02::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 10 && args[1] == "ctregu03" && args[2] == "emitir" {
        contabilidad::ctregu03::emitir(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctregu04" && args[2] == "generar-asiento" {
        contabilidad::ctregu04::generar_asiento(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctregu04" && args[2] == "generar-asientos" {
        contabilidad::ctregu04::generar_asientos(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            Path::new(&args[8]),
            io::stdout().lock(),
        )
    } else if (13..=17).contains(&args.len())
        && args[1] == "ctregu04"
        && args[2] == "generar-registrar"
    {
        let optional_path = |index: usize| {
            args.get(index)
                .filter(|value| value.to_string_lossy() != "-")
                .map(|value| Path::new(value))
        };
        contabilidad::ctregu04::generar_y_registrar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            &args[10].to_string_lossy(),
            Path::new(&args[11]),
            Path::new(&args[12]),
            optional_path(13),
            optional_path(14),
            optional_path(15),
            optional_path(16),
            io::stdout().lock(),
        )
    } else if args.len() == 9
        && args[1] == "asientos-diferencia-cambio"
        && args[2] == "generar-asiento"
    {
        contabilidad::ctregu04::generar_asiento(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9
        && args[1] == "asientos-diferencia-cambio"
        && args[2] == "generar-asientos"
    {
        contabilidad::ctregu04::generar_asientos(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            Path::new(&args[8]),
            io::stdout().lock(),
        )
    } else if args.len() == 12
        && matches!(args[1].to_str(), Some("asientos-cierre" | "ctcier01"))
        && args[2] == "agregar"
    {
        contabilidad::ctcier01::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 13
        && matches!(args[1].to_str(), Some("asientos-cierre" | "ctcier01"))
        && args[2] == "modificar"
    {
        contabilidad::ctcier01::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5
        && matches!(args[1].to_str(), Some("asientos-cierre" | "ctcier01"))
        && args[2] == "eliminar"
    {
        contabilidad::ctcier01::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if let Some(result) = ctmovi25::ejecutar(&args) {
        result
    } else if let Some(result) = consolidacion::ejecutar(&args) {
        result
    } else if args.len() >= 5 && args[1] == "ctcopi07" && args[2] == "fuentes" {
        match args.len() {
            5 => contabilidad::ctcopi07::listar_fuentes(
                Path::new(&args[3]),
                &args[4].to_string_lossy(),
                false,
                io::stdout().lock(),
            ),
            6 if args[5] == "--ejercicio-anterior" => contabilidad::ctcopi07::listar_fuentes(
                Path::new(&args[3]),
                &args[4].to_string_lossy(),
                true,
                io::stdout().lock(),
            ),
            _ => Err("invalid CTCOPI07 source selection arguments".into()),
        }
    } else if args.len() == 5 && args[1] == "ctcopi07" && args[2] == "reemplazar" {
        contabilidad::ctcopi07::aplicar_cambios(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        )
    } else if matches!(args.len(), 9 | 10) && args[1] == "ctcopi07" && args[2] == "con-estado" {
        let description = args.get(9).map(|value| value.to_string_lossy());
        contabilidad::ctcopi07::emitir_con_estado(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            description.as_deref(),
            io::stdout().lock(),
        )
    } else if args.len() >= 3 && args[1] == "ctcopi07" && args[2] == "copiar-conversion" {
        let kind = args.get(9).map(|value| value.to_string_lossy());
        let rate_date = args.get(10).map(|value| value.to_string_lossy());
        let rate_selection = args.get(11).map(|value| value.to_string_lossy());
        let parsed = match (kind.as_deref(), args.len()) {
            (Some(kind @ ("M" | "V")), 11 | 12) => {
                contabilidad::comprobantes::conversion::seleccionar(
                    kind,
                    "",
                    "",
                    "",
                    Some(Path::new(&args[10])),
                )
            }
            (Some("F"), 13 | 14) => contabilidad::comprobantes::conversion::seleccionar(
                "F",
                rate_date.as_deref().unwrap_or_default(),
                rate_selection.as_deref().unwrap_or_default(),
                "",
                Some(Path::new(&args[12])),
            ),
            (Some("C"), 11 | 12) => contabilidad::comprobantes::conversion::seleccionar(
                "C",
                "",
                "",
                rate_date.as_deref().unwrap_or_default(),
                None,
            ),
            _ => Err("invalid CTCOPI07 conversion arguments".into()),
        };
        match parsed {
            Ok(Some(conversion)) => {
                let description_index = if kind.as_deref() == Some("F") {
                    (args.len() == 14).then_some(13)
                } else {
                    (args.len() == 12).then_some(11)
                };
                let description = description_index.map(|index| args[index].to_string_lossy());
                contabilidad::ctcopi07::emitir_con_conversion(
                    Path::new(&args[3]),
                    &args[4].to_string_lossy(),
                    &args[5].to_string_lossy(),
                    &args[6].to_string_lossy(),
                    &args[7].to_string_lossy(),
                    &args[8].to_string_lossy(),
                    conversion,
                    description.as_deref(),
                    io::stdout().lock(),
                )
            }
            Ok(None) => Err("conversion type is required".into()),
            Err(error) => Err(error),
        }
    } else if matches!(args.len(), 7 | 8) && args[1] == "ctcopi07" {
        let description = args.get(7).map(|value| value.to_string_lossy());
        contabilidad::ctcopi07::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            description.as_deref(),
            io::stdout().lock(),
        )
    } else if args.len() == 10
        && args[1] == "comprobantes"
        && args[2] == "copiar"
        && args[8] == "--states"
    {
        contabilidad::comprobantes::copiar_con_estado(
            Path::new(&args[3]),
            Path::new(&args[9]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            None,
            io::stdout().lock(),
        )
    } else if args.len() == 11
        && args[1] == "comprobantes"
        && args[2] == "copiar"
        && args[9] == "--states"
    {
        let description = args.get(8).map(|value| value.to_string_lossy());
        contabilidad::comprobantes::copiar_con_estado(
            Path::new(&args[3]),
            Path::new(&args[10]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            description.as_deref(),
            io::stdout().lock(),
        )
    } else if matches!(args.len(), 8 | 9) && args[1] == "comprobantes" && args[2] == "copiar" {
        let description = args.get(8).map(|value| value.to_string_lossy());
        contabilidad::comprobantes::copiar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            description.as_deref(),
            io::stdout().lock(),
        )
    } else if args.len() == 10
        && args[1] == "comprobantes"
        && args[2] == "relacion"
        && args[5] == "mes"
    {
        contabilidad::comprobantes::relacion::por_mes(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9
        && args[1] == "comprobantes"
        && args[2] == "relacion"
        && args[5] == "subdiario"
    {
        contabilidad::comprobantes::relacion::por_subdiario(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctmovi04" && args[4] == "mes" {
        contabilidad::ctmovi04::por_mes(
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctmovi04" && args[4] == "subdiario" {
        contabilidad::ctmovi04::por_subdiario(
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 11 && args[1] == "comprobantes" && args[2] == "bimoneda" {
        contabilidad::comprobantes::bimoneda::emitir(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 9 || args.len() == 10)
        && args[1] == "comprobantes"
        && args[2] == "reporte"
    {
        contabilidad::comprobantes::reporte::emitir(
            Path::new(&args[3]),
            Path::new(&args[4]),
            optional_path(&args, 9),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 8 || args.len() == 9) && args[1] == "ctmovi06" {
        contabilidad::ctmovi06::emitir(
            Path::new(&args[2]),
            Path::new(&args[3]),
            optional_path(&args, 8),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 7 || args.len() == 9)
        && args[1] == "comprobantes"
        && args[2] == "situacion"
    {
        let search = (args.len() == 9).then(|| {
            (
                args[7].to_string_lossy().into_owned(),
                args[8].to_string_lossy().into_owned(),
            )
        });
        contabilidad::ctmovi02::emitir(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            search
                .as_ref()
                .map(|(subjournal, voucher)| (subjournal.as_str(), voucher.as_str())),
            io::stdout().lock(),
        )
    } else if let Some(result) = ctmovi02::dispatch(&args) {
        result
    } else if args.len() == 5 && args[1] == "ctmovi90" {
        contabilidad::ctmovi90::emitir(
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "comprobantes" && args[2] == "totales" {
        contabilidad::comprobantes::reporte_totales(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "ctmovi26" {
        contabilidad::ctmovi26::reporte_totales(
            Path::new(&args[2]),
            Path::new(&args[3]),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctmovi26" && args[2] == "anual" {
        contabilidad::ctmovi26::reporte_anual(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "comprobantes" && args[2] == "faltantes" {
        contabilidad::comprobantes::faltantes::emitir(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctmovi14" {
        contabilidad::ctmovi14::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() >= 2 && args[1] == "ctbals01" {
        contabilidad::ctbals01::run(&args[2..], io::stdout().lock())
    } else if args.len() >= 4 && args[1] == "ctbals02" {
        contabilidad::ctbals02::run(&args[2..], io::stdout().lock())
    } else if args.len() >= 3 && args[1] == "ctbals03" {
        contabilidad::ctbals03::run(&args[2..], io::stdout().lock())
    } else if args.len() == 14 && args[1] == "plan-cuentas-sunat" && args[2] == "pendientes" {
        contabilidad::plan_cuentas_sunat::previo::pendientes(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            &args[10].to_string_lossy(),
            optional_path(&args, 11),
            optional_path(&args, 12),
            optional_path(&args, 13),
            io::stdout().lock(),
        )
    } else if args.len() == 14 && args[1] == "plan-cuentas-sunat" && args[2] == "previo" {
        contabilidad::plan_cuentas_sunat::previo::generar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            &args[10].to_string_lossy(),
            optional_path(&args, 11),
            optional_path(&args, 12),
            optional_path(&args, 13),
            io::stdout().lock(),
        )
    } else if args.len() == 4
        && args[1] == "plan-cuentas-sunat"
        && args[2] == "asignaciones"
        && args[3] == "inicializar"
    {
        contabilidad::plan_cuentas_sunat::inicializar_asignaciones(io::stdout().lock())
    } else if args.len() == 9
        && args[1] == "plan-cuentas-sunat"
        && args[2] == "asignaciones"
        && args[3] == "asignar"
    {
        contabilidad::plan_cuentas_sunat::asignar(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "plan-cuentas-sunat"
        && args[2] == "asignaciones"
        && args[3] == "listar"
    {
        contabilidad::plan_cuentas_sunat::listar_asignaciones(
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 6
        && args[1] == "plan-cuentas-sunat"
        && args[2] == "asignaciones"
        && args[3] == "eliminar"
    {
        contabilidad::plan_cuentas_sunat::desasignar(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "plan-cuentas-sunat" && args[2] == "inicializar" {
        contabilidad::plan_cuentas_sunat::inicializar(io::stdout().lock())
    } else if args.len() == 4 && args[1] == "plan-cuentas-sunat" && args[2] == "importar" {
        contabilidad::plan_cuentas_sunat::importar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 4 && args[1] == "plan-cuentas-sunat" && args[2] == "listar" {
        contabilidad::plan_cuentas_sunat::listar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 4 && args[1] == "plan-cuentas-sunat" && args[2] == "ordenar" {
        contabilidad::plan_cuentas_sunat::ordenar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 5 && args[1] == "plan-cuentas-sunat" && args[2] == "consultar" {
        contabilidad::plan_cuentas_sunat::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "plan-cuentas-sunat" && args[2] == "buscar" {
        contabilidad::plan_cuentas_sunat::buscar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "plan-cuentas-sunat" && args[2] == "eliminar" {
        contabilidad::plan_cuentas_sunat::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "plan-cuentas-sunat" && args[2] == "agregar" {
        contabilidad::plan_cuentas_sunat::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "plan-cuentas-sunat" && args[2] == "modificar" {
        contabilidad::plan_cuentas_sunat::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "plan-cuentas" && args[2] == "modificar" {
        contabilidad::plan_de_cuentas::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "plan-cuentas" && args[2] == "configurar" {
        contabilidad::plan_de_cuentas::configurar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "plan-cuentas" && args[2] == "configurar-externa" {
        contabilidad::plan_de_cuentas::configurar_externa(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "plan-cuentas" && args[2] == "configurar-estado" {
        contabilidad::plan_de_cuentas::configurar_estado(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 18 && args[1] == "plan-cuentas" && args[2] == "configurar-control" {
        contabilidad::plan_de_cuentas::configurar_control(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            &args[13].to_string_lossy(),
            &args[14].to_string_lossy(),
            &args[15].to_string_lossy(),
            &args[16].to_string_lossy(),
            &args[17].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5
        && args[1] == "plan-cuentas"
        && args[2] == "formatos"
        && args[3] == "importar"
    {
        contabilidad::formatos_cuenta::importar(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 11
        && args[1] == "plan-cuentas"
        && args[2] == "formatos"
        && args[3] == "configurar"
    {
        contabilidad::plan_de_cuentas::configurar_formatos(
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 12
        && args[1] == "plan-cuentas"
        && args[2] == "formatos"
        && args[3] == "configurar-alternos"
    {
        contabilidad::plan_de_cuentas::configurar_formatos_alternos(
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "plan-cuentas" && args[2] == "eliminar" {
        contabilidad::plan_de_cuentas::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "plan-cuentas" && args[2] == "agregar" {
        contabilidad::plan_de_cuentas::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (args.len() == 4 || args.len() == 5)
        && args[1] == "plan-cuentas"
        && args[2] == "consultar"
    {
        contabilidad::plan_de_cuentas::consultar(
            Path::new(&args[3]),
            &args.get(4).map(|v| v.to_string_lossy()).unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "plan-cuentas" && args[2] == "automaticas" {
        contabilidad::plan_de_cuentas_reportes::automaticas(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctplan06" {
        contabilidad::ctplan06::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "plan-cuentas" && args[2] == "por-formato" {
        contabilidad::plan_de_cuentas_reportes::por_formato(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if (4..=7).contains(&args.len()) && args[1] == "journal-ledger" {
        contabilidad::libro_mayor::render(
            Path::new(&args[2]),
            Path::new(&args[3]),
            optional_path(&args, 4),
            optional_path(&args, 5),
            optional_path(&args, 6),
            io::stdout().lock(),
        )
    } else if args.len() >= 10
        && (args[1] == "libro-mayor-bimoneda" || args[1] == contabilidad::ctmayo01::LEGACY_COMMAND)
    {
        emitir_libro_mayor_bimoneda(&args)
    } else if args.len() == 3 && args[1] == "centros-costo" && args[2] == "crear" {
        contabilidad::centros_costo::crear(io::stdout().lock())
    } else if (args.len() == 4 || args.len() == 5)
        && args[1] == "centros-costo"
        && args[2] == "listar"
    {
        contabilidad::centros_costo::consultar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "centros-costo" && args[2] == "agregar" {
        contabilidad::centros_costo::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "centros-costo" && args[2] == "modificar" {
        contabilidad::centros_costo::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "centros-costo" && args[2] == "eliminar" {
        contabilidad::centros_costo::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            (args[5] != "-").then(|| Path::new(&args[5])),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && is_transfer_table_command(&args)
        && args[2] == "aplicar-equivalencias"
    {
        ejecutar_equivalencias_transferencias(&args)
    } else if (args.len() == 6 || args.len() == 7)
        && is_transfer_table_command(&args)
        && args[2] == "listar"
    {
        contabilidad::cttran01::consultar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args
                .get(6)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if (args.len() == 10 || args.len() == 11)
        && is_transfer_table_command(&args)
        && args[2] == "agregar"
    {
        let distribution_center = args.get(10).map(|value| value.to_string_lossy());
        contabilidad::cttran01::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            distribution_center.as_deref(),
            io::stdout().lock(),
        )
    } else if (args.len() == 11 || args.len() == 12)
        && is_transfer_table_command(&args)
        && args[2] == "modificar"
    {
        let distribution_center = args.get(11).map(|value| value.to_string_lossy());
        contabilidad::cttran01::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            distribution_center.as_deref(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && is_transfer_table_command(&args) && args[2] == "eliminar" {
        contabilidad::cttran01::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 4 && is_transfer_table_command(&args) && args[2] == "importar" {
        contabilidad::cttran01::importar(Path::new(&args[3]), io::stdout().lock())
    } else if (args.len() == 4 || args.len() == 5)
        && (args[1] == "numeracion-comprobantes" || args[1] == "ctnume01")
        && args[2] == "listar"
    {
        contabilidad::ctnume01::listar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && (args[1] == "numeracion-comprobantes" || args[1] == "ctnume01")
        && args[2] == "agregar"
    {
        contabilidad::ctnume01::agregar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8
        && (args[1] == "numeracion-comprobantes" || args[1] == "ctnume01")
        && args[2] == "modificar"
    {
        contabilidad::ctnume01::modificar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && (args[1] == "numeracion-comprobantes" || args[1] == "ctnume01")
        && args[2] == "eliminar"
    {
        contabilidad::ctnume01::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6
        && (args[1] == "numeracion-comprobantes" || args[1] == "ctnume01")
        && args[2] == "ultimo-real"
    {
        contabilidad::ctnume01::ultimo_real(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "import-accounts" {
        contabilidad::plan_de_cuentas::import_accounts(Path::new(&args[2]), io::stdout().lock())
    } else if args.len() == 4 && args[1] == "account-totals" {
        movements::summarize(
            Path::new(&args[2]),
            Path::new(&args[3]),
            io::stdout().lock(),
        )
    } else if args.len() >= 5 && args[1] == "comprobantes" && args[2] == "bancos" {
        comprobantes_bancos(&args)
    } else if args.len() >= 2 && args[1] == "ctcheq01" {
        ctcheq01(&args)
    } else if args.len() >= 2 && args[1] == "ctcheq08" {
        ctcheq08(&args)
    } else if args.len() >= 5 && args[1] == "comprobantes" && args[2] == "cheques" {
        comprobantes_cheques(&args)
    } else if args.len() >= 5 && args[1] == "comprobantes" && args[2] == "cheques-auto" {
        comprobantes_cheques_auto(&args, COMPROBANTES_CHEQUES_AUTO_USAGE)
    } else if args.len() == 7 && args[1] == "ctbanc01" {
        contabilidad::ctbanc01::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctbanc03" {
        contabilidad::ctbanc03::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctbanc04" {
        contabilidad::ctbanc04::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 11 && args[1] == "ctbanc02" {
        contabilidad::ctbanc02::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctcheq02" {
        contabilidad::ctcheq02::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 10 && args[1] == "ctcheq09" {
        contabilidad::ctcheq09::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctcheq10" {
        contabilidad::ctcheq10::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "ctcheq04" && args[2] == "importar" {
        contabilidad::ctcheq04::importar(Path::new(&args[3]), io::stdout().lock())
    } else if (args.len() == 4 || args.len() == 5) && args[1] == "ctcheq04" && args[2] == "listar" {
        let query = args
            .get(4)
            .map(|query| query.to_string_lossy().into_owned());
        contabilidad::ctcheq04::listar(Path::new(&args[3]), query.as_deref(), io::stdout().lock())
    } else if args.len() == 5 && args[1] == "ctcheq04" && args[2] == "consultar" {
        contabilidad::ctcheq04::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 13 && args[1] == "ctcheq04" && args[2] == "agregar" {
        contabilidad::ctcheq04::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctcheq04" && args[2] == "modificar" {
        contabilidad::ctcheq04::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctcheq04" && args[2] == "eliminar" {
        contabilidad::ctcheq04::eliminar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "ctcheq05" && args[2] == "texto" {
        contabilidad::ctcheq05::emit_text(Path::new(&args[3]), io::stdout().lock())
    } else if (args.len() == 11 || args.len() == 12) && args[1] == "ctcheq05" {
        let characters_per_inch = args
            .get(11)
            .map(|value| value.to_string_lossy().parse::<usize>().unwrap_or(0))
            .unwrap_or(12);
        contabilidad::ctcheq05::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            Path::new(&args[7]),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            characters_per_inch,
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctcheq06" {
        contabilidad::ctcheq06::emit(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if matches!(args.len(), 11 | 12 | 13 | 14 | 15) && args[1] == "sumas-saldos" {
        balances::emitir_sumas_saldos(&args)
    } else if matches!(args.len(), 12 | 13 | 15 | 16)
        && args[1] == "balance-general"
        && args[2] == "analitico"
    {
        balances::emitir_balance_general_analitico(&args)
    } else if matches!(args.len(), 13 | 14 | 16 | 17)
        && args[1] == "balance-general"
        && args[2] == "analisis"
    {
        balances::emitir_balance_general_analisis(&args)
    } else if matches!(args.len(), 14 | 15 | 17 | 18)
        && args[1] == "balance-general"
        && args[2] == "doce-meses"
    {
        balances::emitir_balance_general_doce_meses(&args)
    } else if matches!(args.len(), 10 | 11 | 13 | 14) && args[1] == "ctvari06" {
        emitir_ctvari06(&args)
    } else if matches!(args.len(), 18 | 19 | 21 | 22) && args[1] == "ctbala03" {
        emitir_ctbala03(&args)
    } else if args.get(1).is_some_and(|command| command == "ctbala27") {
        emitir_ctbala27(&args)
    } else if args.get(1).is_some_and(|command| command == "ctbala04") {
        emitir_ctbala04(&args)
    } else if args.get(1).is_some_and(|command| command == "ctbala10") {
        emitir_ctbala10(&args)
    } else if matches!(args.len(), 20..=23) && args[1] == "ctgraf01" {
        emitir_ctgraf01(&args)
    } else if args.len() >= 3 && args[1] == "ctpres11" {
        emitir_ctpres11(&args)
    } else if args.len() >= 3
        && (args[1] == "ctpres30" || args[1] == contabilidad::ctpres31::LEGACY_COMMAND)
    {
        emitir_ctpres(&args, &args[1].to_string_lossy())
    } else if args.len() == 12 && args[1] == "ctpres13" {
        emitir_ctpres13(&args)
    } else if args.len() == 18 && args[1] == "ctpres15" {
        emitir_ctpres15(&args)
    } else if args.len() == 19 && args[1] == "ctpres16" {
        emitir_ctpres16(&args)
    } else if args.len() == 15 && args[1] == "ctproa05" {
        emitir_ctproa05(&args)
    } else if args.len() >= 3 && args[1] == "cpproa01" {
        emitir_cpproa01(&args)
    } else if args.len() == 15 && args[1] == "ctpres12" {
        emitir_ctpres12(&args)
    } else if args.len() == 16 && args[1] == "ctpcdcb" {
        emitir_ctpcdcb(&args)
    } else if args.len() == 15 && args[1] == "ctpres17" {
        emitir_ctpres17(&args)
    } else if args.len() >= 13 && args[1] == "ctpres40" {
        emitir_ctpres40(&args)
    } else if matches!(args.len(), 13 | 14 | 16 | 17)
        && args[1] == "ganancias-perdidas"
        && args[2] == "rubros"
    {
        ganancias_perdidas::emitir_ganancias_perdidas_rubros(&args)
    } else if matches!(args.len(), 13 | 14 | 16 | 17)
        && args[1] == "ganancias-perdidas"
        && args[2] == "mes-acumulado"
    {
        ganancias_perdidas::emitir_ganancias_perdidas_mes_acumulado(&args)
    } else if matches!(args.len(), 16 | 17 | 19 | 20)
        && args[1] == "ganancias-perdidas"
        && args[2] == "historico-ajustado"
    {
        ganancias_perdidas::emitir_ganancias_perdidas_historico_ajustado(&args)
    } else if matches!(args.len(), 16 | 17 | 19 | 20)
        && args[1] == "ctgyp02"
        && args[2] == "historico-ajustado"
    {
        ganancias_perdidas::emitir_ganancias_perdidas_historico_ajustado(&args)
    } else if matches!(args.len(), 12..=17) && args[1] == "ctgyp01" && args[2] == "emitir" {
        ganancias_perdidas::emitir_ganancias_perdidas_mes_acumulado(&args)
    } else if matches!(args.len(), 13 | 14 | 16 | 17)
        && args[1] == "ganancias-perdidas"
        && args[2] == "analisis"
    {
        ganancias_perdidas::emitir_ganancias_perdidas_analisis(&args)
    } else if matches!(args.len(), 12 | 13 | 14 | 15 | 16 | 17)
        && args[1] == "ctgyp05"
        && args[2] == "emitir"
    {
        ganancias_perdidas::emitir_ctgyp05(&args)
    } else if matches!(args.len(), 13 | 14 | 16 | 17)
        && (args[1] == "ctgyp03" || args[1] == "ctgyp07")
    {
        ganancias_perdidas::emitir_ctgyp_comparativo(&args)
    } else if args.get(1).is_some_and(|arg| arg == "ctgyp09") {
        contabilidad::ctgyp09::run(&args)
    } else if args.get(1).is_some_and(|arg| arg == "ctgyp10") {
        contabilidad::ctgyp10::run(&args)
    } else if args.get(1).is_some_and(|arg| arg == "ctgyp11") {
        contabilidad::ctgyp11::run(&args)
    } else if args.len() == 13 && args[1] == "ctcost90" {
        contabilidad::ctcost90::run(&args)
    } else if matches!(args.len(), 12 | 14) && args[1] == "ctgyp15b" {
        ganancias_perdidas::emitir_ctgyp15b(&args)
    } else if matches!(args.len(), 16 | 19) && args[1] == "ctgyp13" {
        ganancias_perdidas::emitir_ctgyp13(&args)
    } else if matches!(args.len(), 20 | 22 | 23 | 25) && args[1] == "ctgyp70" {
        ganancias_perdidas::emitir_ctgyp70(&args)
    } else if matches!(args.len(), 16 | 19) && args[1] == "ctgyp08" {
        ganancias_perdidas::emitir_ctgyp08(&args)
    } else if matches!(args.len(), 11..=15) && args[1] == "ctlist10" && args[2] == "emitir" {
        ganancias_perdidas::emitir_ctlist10(&args)
    } else if matches!(args.len(), 11..=15) && args[1] == "ctlist11" && args[2] == "emitir" {
        ganancias_perdidas::emitir_ctlist11(&args)
    } else if matches!(args.len(), 12..=16) && args[1] == "ctlist12" && args[2] == "emitir" {
        ganancias_perdidas::emitir_ctlist12(&args)
    } else if matches!(args.len(), 13 | 16) && args[1] == "ctcost07" {
        emitir_ctcost07(&args)
    } else if matches!(args.len(), 10 | 14) && args[1] == "ctmayo02" {
        emitir_ctmayo02(&args)
    } else if args.len() >= 3 && args[1] == "ctmayo07" {
        emitir_ctmayo07(&args)
    } else if args.len() >= 3 && args[1] == "ctmayo08" {
        emitir_ctmayo08(&args)
    } else if args.len() >= 3 && args[1] == "ctmayo06" {
        emitir_ctmayo06(&args)
    } else if args.len() >= 3 && args[1] == "ctmayo43" {
        emitir_ctmayo43(&args)
    } else if args.len() >= 3 && args[1] == "ctmayo44" {
        emitir_ctmayo44(&args)
    } else if (12..=17).contains(&args.len()) && args[1] == "ctmayo40" {
        emitir_ctmayo40(&args)
    } else if args.len() >= 12 && args[1] == "ctdocu30" {
        emitir_ctdocu30(&args)
    } else if args.len() >= 3 && args[1] == "ctbalc01" && args[2] == "anexos" {
        balances::emitir_ctbalc01_anexos(&args)
    } else if args.len() >= 3 && args[1] == "ctbalc13" {
        balances::emitir_ctbalc13(&args)
    } else if args.len() >= 3 && args[1] == "ctbalc14" {
        balances::emitir_ctbalc14(&args)
    } else if args.len() >= 3 && args[1] == "ctbalc16" {
        balances::emitir_ctbalc16(&args)
    } else if args.len() >= 3 && args[1] == "ctbalc17" {
        balances::emitir_ctbalc17(&args)
    } else if args.len() >= 3 && args[1] == "ctbalc18" {
        balances::emitir_ctbalc18(&args)
    } else if args.len() >= 3 && args[1] == "ctbalh11" {
        balances::emitir_ctbalh11(&args)
    } else if args.len() >= 3 && args[1] == "ctbalc01" && args[2] == "detalle" {
        balances::emitir_ctbalc01_detalle(&args)
    } else if (6..=9).contains(&args.len()) && args[1] == "ctbalc01" {
        balances::emitir_ctbalc01(&args)
    } else if matches!(args.len(), 8 | 11) && args[1] == "ctmayo03" {
        emitir_ctmayo03(&args)
    } else if matches!(args.len(), 11 | 12 | 14 | 15) && args[1] == "ctmayo04" {
        emitir_ctmayo04(&args)
    } else if matches!(args.len(), 11 | 15) && args[1] == "ctmayo05" {
        emitir_ctmayo05(&args)
    } else if matches!(args.len(), 15 | 18)
        && args[1] == "costos"
        && args[2] == "centro-rubro-cuenta"
    {
        emitir_ctcost08(&args)
    } else if matches!(args.len(), 13 | 16) && args[1] == "ctcost05" {
        emitir_ctcost05(&args)
    } else if matches!(args.len(), 11 | 12) && args[1] == "ctdiar02" {
        emitir_ctdiar02(&args)
    } else if matches!(args.len(), 14..=18) && args[1] == "ctdocu13" && args[2] == "emitir" {
        emitir_ctdocu13(&args)
    } else if args.len() == 21 && args[1] == "estado-cuenta" && args[2] == "documento" {
        emitir_estado_cuenta_documento(&args)
    } else if args.len() == 13 && args[1] == "estado-cuenta" && args[2] == "anexo-bimoneda" {
        emitir_ctanac03(&args)
    } else if args.len() == 14 && args[1] == "estado-cuenta" && args[2] == "anexo" {
        emitir_estado_cuenta_anexo(&args)
    } else if args.len() == 18 && args[1] == "ctanac02" {
        emitir_ctanac02(&args)
    } else if args.len() == 11 && args[1] == "ctanac04" {
        emitir_ctanac04(&args)
    } else if args.len() == 12 && args[1] == "ctanac05" {
        emitir_ctanac05(&args)
    } else if args.len() == 11 && args[1] == "ctanac06" {
        emitir_ctanac06(&args)
    } else if args.len() == 18 && args[1] == "ctanre02" {
        emitir_ctanre02(&args)
    } else if args.len() == 13 && args[1] == "ctanre01" {
        emitir_ctanre01(&args)
    } else if args.len() == 14 && args[1] == "ctanre03" {
        emitir_ctanre03(&args)
    } else if args.len() == 14 && args[1] == "ctregc10" {
        emitir_ctregc10(&args)
    } else if args.len() == 6 && args[1] == "ctdiar03" {
        emitir_ctdiar03(&args)
    } else if args.len() == 11 && args[1] == "ctdiar04" {
        emitir_ctdiar04(&args)
    } else if args.len() >= 3 && args[1] == "ctdiar05" {
        emitir_ctdiar05(&args)
    } else if args.len() == 14 && args[1] == "ctlibr51" {
        ctlibr::emitir_ctlibr51(&args)
    } else if args.len() == 10 && args[1] == "ctlibr52" {
        ctlibr::emitir_ctlibr52(&args)
    } else if matches!(args.len(), 13..=17) && args[1] == "ctlibr32" {
        ctlibr::emitir_ctlibr32(&args)
    } else if matches!(args.len(), 16 | 17) && args[1] == "ctlibr33" {
        ctlibr::emitir_ctlibr33(&args)
    } else if matches!(args.len(), 16 | 17) && args[1] == "ctlibr34" {
        ctlibr::emitir_ctlibr34(&args)
    } else if matches!(args.len(), 16 | 17) && args[1] == "ctlibr35" {
        ctlibr::emitir_ctlibr35(&args)
    } else if matches!(args.len(), 16 | 17) && args[1] == "ctlibr36" {
        ctlibr::emitir_ctlibr36(&args)
    } else if args.len() >= 3 && args[1] == "ctlibr89" {
        ctlibr::ejecutar_ctlibr89(&args)
    } else if matches!(args.len(), 15 | 16) && args[1] == "ctlibr311" {
        ctlibr::emitir_ctlibr311(&args)
    } else if matches!(args.len(), 16 | 17) && args[1] == "ctlibr312" {
        ctlibr::emitir_ctlibr312(&args)
    } else if matches!(args.len(), 16 | 17) && args[1] == "ctlibr313" {
        ctlibr::emitir_ctlibr313(&args)
    } else if matches!(args.len(), 14 | 15) && args[1] == "ctlibr314" {
        ctlibr::emitir_ctlibr314(&args)
    } else if args.len() >= 2 && args[1] == "ctlibr315" {
        ctlibr::ejecutar_ctlibr315(&args)
    } else if matches!(args.len(), 10 | 11 | 13 | 14) && args[1] == "ctlibr317" {
        ctlibr::emitir_ctlibr317(&args)
    } else if args.len() >= 2 && args[1] == "ctlibr316" {
        ctlibr::ejecutar_ctlibr316(&args)
    } else if args.len() == 13 && args[1] == "ctlibr61" {
        ctlibr::emitir_ctlibr61(&args)
    } else if args.len() == 16 && args[1] == "ctlibr11" {
        ctlibr::emitir_ctlibr11(&args)
    } else if matches!(args.len(), 14 | 17) && args[1] == "ctlibr12" {
        ctlibr::emitir_ctlibr12(&args)
    } else if args.len() == 8 && args[1] == "ctple11" {
        emitir_ctple11(&args)
    } else if args.len() == 7 && args[1] == "ctple12" {
        emitir_ctple12(&args)
    } else if args.len() == 10 && args[1] == "ctregb01" {
        emitir_ctregb01(&args)
    } else if args.len() == 15 && args[1] == "ctregb02" {
        emitir_ctregb02(&args)
    } else if args.len() == 16 && args[1] == "ctregb03" {
        emitir_ctregb03(&args)
    } else if args.len() == 15 && args[1] == "ctregb04" {
        emitir_ctregb04(&args)
    } else if args.get(1).is_some_and(|command| command == "ctcuar06") {
        ejecutar_ctcuar06(&args)
    } else if args.get(1).is_some_and(|command| command == "ctfluj01") {
        emitir_ctfluj01(&args)
    } else if args.get(1).is_some_and(|command| command == "ctfluj02") {
        emitir_ctfluj02(&args)
    } else if args.get(1).is_some_and(|command| command == "ctfluj03") {
        emitir_ctfluj03(&args)
    } else if args.get(1).is_some_and(|command| command == "ctpatn01") {
        emitir_ctpatn01(&args)
    } else if args.get(1).is_some_and(|command| command == "ctpatn03") {
        emitir_ctpatn03(&args)
    } else if args.len() == 10 && args[1] == "ctdiar06" {
        emitir_ctdiar06(&args)
    } else if args.len() == 15 && args[1] == "ctcpl557" {
        emitir_ctcpl557(&args)
    } else if args.len() >= 3 && args[1] == "ctple531" {
        ple_additional::emitir_ctple531(&args)
    } else if args.len() >= 3 && args[1] == "ctplm531" {
        ple_additional::emitir_ctplm531(&args)
    } else if args.len() >= 3 && args[1] == "ctplea11" {
        ple_additional::emitir_ctplea11(&args)
    } else if args.len() >= 3 && args[1] == "ctcpl510" {
        emitir_ctcpl510(&args)
    } else if args.len() >= 3 && args[1] == "ctplec01" {
        ple_additional::emitir_ctplec01(&args)
    } else if args.len() >= 3 && args[1] == "ctple501" {
        ple_additional::emitir_ctple501(&args)
    } else if args.len() >= 3 && args[1] == "ctcpl530" {
        emitir_ctcpl530(&args)
    } else if args.len() >= 3 && args[1] == "ctplec03" {
        ple_additional::emitir_ctplec03(&args)
    } else if args.len() >= 3 && args[1] == "ctple503" {
        ple_additional::emitir_ctple503(&args)
    } else if args.len() >= 3 && args[1] == "ctlib581" {
        emitir_ctlib581(&args)
    } else if args.len() >= 3 && args[1] == "ctplec33" {
        emitir_ctplec33(&args)
    } else if args.len() >= 3 && args[1] == "ctregv12" {
        ejecutar_ctregv12(&args)
    } else if args.len() >= 3 && args[1] == "ctregv14" {
        ejecutar_ctregv14(&args)
    } else if args.len() >= 3 && args[1] == "ctregv11" {
        emitir_ctregv11(&args)
    } else if args.len() >= 3 && args[1] == "ctregv13" {
        emitir_ctregv13(&args)
    } else if args.len() >= 3 && args[1] == "ctregv15" {
        emitir_ctregv15(&args)
    } else if args.len() >= 3 && args[1] == "ctregv16" {
        emitir_ctregv16(&args)
    } else if args.len() >= 3 && args[1] == "ctregv17" {
        emitir_ctregv17(&args)
    } else if args.len() >= 3 && args[1] == "ctregv18" {
        emitir_ctregv18(&args)
    } else if args.len() >= 3 && args[1] == "ctregv19" {
        emitir_ctregv19(&args)
    } else if args.len() >= 3 && args[1] == "ctregv20" {
        emitir_ctregv20(&args)
    } else if args.len() >= 3 && args[1] == "ctregv21" {
        emitir_ctregv21(&args)
    } else if args.len() >= 3 && args[1] == "ctregv33" {
        emitir_ctregv33(&args)
    } else if args.len() >= 3 && args[1] == "ctlist13" {
        emitir_ctlist13(&args)
    } else if args.len() >= 3 && args[1] == "ventas-por-cliente" {
        emitir_ventas_por_cliente(&args)
    } else if args.len() >= 3 && args[1] == "ctcpl514" {
        emitir_ctcpl514(&args)
    } else if args.len() >= 3 && args[1] == "ctple514" {
        emitir_ctple514(&args)
    } else if args.len() >= 3 && args[1] == "ctplec11" {
        emitir_ctplec11(&args)
    } else if args.len() >= 3 && args[1] == "ctple515" {
        emitir_ctple515(&args)
    } else if args.len() >= 3 && args[1] == "ctcpl514-simplificado" {
        emitir_ctcpl514_simplificado(&args)
    } else if args.len() >= 3 && args[1] == "ctcpl533" {
        emitir_ctcpl533(&args)
    } else if args.len() >= 3 && args[1] == "ctlibr82" {
        ctlibr::ejecutar_ctlibr82(&args)
    } else if args.len() >= 3 && args[1] == "ctlibc82" {
        ejecutar_ctlibc82(&args)
    } else if args.len() >= 3 && args[1] == "ctrgnd01" {
        ejecutar_ctrgnd01(&args)
    } else if args.len() >= 3 && args[1] == "ctrgnd02" {
        ejecutar_ctrgnd02(&args)
    } else if args.len() >= 3 && args[1] == "ctrgnd03" {
        ejecutar_ctrgnd03(&args)
    } else if args.len() >= 3 && args[1] == "ctcpl534" {
        emitir_ctcpl534(&args)
    } else if args.len() >= 3 && args[1] == "ctlib582" {
        emitir_ctlib582(&args)
    } else if args.len() >= 3 && args[1] == "ctcpl535" {
        emitir_ctcpl535(&args)
    } else if args.len() >= 3 && args[1] == "ctplec22" {
        emitir_ctplec22(&args)
    } else if args.len() == 13 && args[1] == "ctple51" {
        emitir_ctple51(&args)
    } else if args.len() == 13 && args[1] == "ctplec51" {
        emitir_ctplec51(&args)
    } else if args.len() == 13 && args[1] == "ctple551" {
        emitir_ctple551(&args)
    } else if args.len() == 14 && args[1] == "ctple553" {
        emitir_ctple553(&args)
    } else if args.len() == 13 && args[1] == "ctple52" {
        emitir_ctple52(&args)
    } else if args.len() == 13 && args[1] == "ctplec52" {
        emitir_ctplec52(&args)
    } else if args.len() == 13 && args[1] == "ctple552" {
        emitir_ctple552(&args)
    } else if args.len() == 13 && args[1] == "ctple561" {
        emitir_ctple561(&args)
    } else if args.len() == 14 && args[1] == "ctple562" {
        emitir_ctple562(&args)
    } else if args.len() == 13 && args[1] == "ctplec61" {
        emitir_ctplec61(&args)
    } else if args.len() == 13 && args[1] == "ctple61" {
        emitir_ctple61(&args)
    } else if matches!(args.len(), 7 | 8) && args[1] == "ctdiar01" {
        emitir_ctdiar01(&args)
    } else if matches!(args.len(), 14 | 17) && args[1] == "ctcost09" {
        emitir_ctcost09(&args)
    } else if let Some(result) = ctcost::dispatch(&args) {
        result
    } else if args.len() == 15 && args[1] == "ctcost41" {
        emitir_ctcost41(&args)
    } else if let Some(result) = ctarea::dispatch(&args) {
        result
    } else if args.len() == 15 && args[1] == "ctcost42" {
        emitir_ctcost42(&args)
    } else if args.len() == 14 && args[1] == "ctcost43" {
        emitir_ctcost43(&args)
    } else if args.len() == 8 && args[1] == "ctcost44" {
        emitir_ctcost44(&args)
    } else if args.len() == 19 && args[1] == "ctpvc01" {
        emitir_ctpvc01(&args)
    } else if args.len() == 7 && args[1] == "ctutil05" && args[2] == "crear-ejercicio" {
        contabilidad::ctutil05::crear_ejercicio(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctutil05" && args[2] == "copiar-modelo" {
        contabilidad::ctutil05::copiar_modelo(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            Path::new(&args[7]),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctutil05" && args[2] == "crear-desde-plantilla" {
        let account_csv = (args[8] != "-").then(|| Path::new(&args[8]));
        contabilidad::ctutil05::crear_desde_plantilla(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            Path::new(&args[7]),
            account_csv,
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "ctutil05"
        && args[2] == "crear-compania-pcge2020-modelo"
    {
        contabilidad::ctutil05::crear_compania_pcge2020_modelo(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            Path::new(&args[5]),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() >= 3 && args[1] == "ctcias" {
        ejecutar_ctcias(&args)
    } else if args.len() >= 3 && args[1] == "ctcomp01" {
        ejecutar_ctcomp01(&args)
    } else if args.len() >= 3 && args[1] == "ctcond01" {
        ejecutar_ctcond01(&args)
    } else if args.len() >= 3 && args[1] == "ventas-parametros" {
        ejecutar_parametros_ventas(&args)
    } else if args.len() == 10 && args[1] == "ctmovi08" {
        contabilidad::ctmovi08::emitir(
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 10 && args[1] == "ctmovi28" {
        contabilidad::ctmovi28::emitir(
            Path::new(&args[2]),
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() >= 3 && args[1] == "ctmovi09" {
        ctmovi_postings::ejecutar_ctmovi09(&args)
    } else if args.len() >= 3 && args[1] == "ctmovi07" {
        ctmovi_postings::ejecutar_ctmovi07(&args)
    } else if args.len() >= 3 && args[1] == "ctmovi31" {
        ctmovi_postings::ejecutar_ctmovi31(&args)
    } else if args.len() >= 3 && args[1] == "ctmovi36" {
        ctmovi_postings::ejecutar_ctmovi36(&args)
    } else if args.len() >= 3 && args[1] == "ctmovi38" {
        ctmovi_postings::ejecutar_ctmovi38(&args)
    } else if args.len() >= 3 && args[1] == "ctmovi48" {
        ctmovi_postings::ejecutar_ctmovi48(&args)
    } else if args.len() >= 3 && args[1] == "ctmovf09" {
        ctmovi_postings::ejecutar_ctmovf09(&args)
    } else if args.len() >= 3
        && (args[1] == "ctmovi43" || args[1] == "ctmovi45" || args[1] == "ctmovi70")
    {
        ctmovi_postings::ejecutar_ctmovi43_45(&args)
    } else if args.get(1).is_some_and(|command| command == "ctdetr01") {
        ejecutar_ctdetr01(&args)
    } else if args.get(1).is_some_and(|command| command == "ctback01") {
        ejecutar_ctback01(&args)
    } else if args
        .get(1)
        .is_some_and(|command| command == "transferir-configuracion")
    {
        ejecutar_transferir_configuracion(&args)
    } else if (5..=7).contains(&args.len()) && args[1] == "ctcomc01" && args[2] == "generar" {
        emitir_ctcomc01(&args)
    } else if (9..=12).contains(&args.len()) && args[1] == "ctregc27" && args[2] == "generar" {
        let trailing = &args[9..];
        let parsed_options =
            (|| -> Result<(Option<usize>, Option<usize>), Box<dyn std::error::Error>> {
                let mut adjustment_index = None;
                let mut cash_document_types_index = None;
                let mut seen_named_option = false;
                let mut index = 0;
                while index < trailing.len() {
                    match trailing[index].as_os_str() {
                        value if value == std::ffi::OsStr::new("--cash-document-types") => {
                            if cash_document_types_index.is_some()
                                || index + 1 == trailing.len()
                                || trailing[index + 1].to_string_lossy().starts_with("--")
                            {
                                return Err(CTREGC27_USAGE.into());
                            }
                            cash_document_types_index = Some(10 + index);
                            seen_named_option = true;
                            index += 2;
                        }
                        value if value.to_string_lossy().starts_with("--") => {
                            return Err(CTREGC27_USAGE.into());
                        }
                        _ => {
                            if seen_named_option || adjustment_index.is_some() {
                                return Err(CTREGC27_USAGE.into());
                            }
                            adjustment_index = Some(9 + index);
                            index += 1;
                        }
                    }
                }
                Ok((adjustment_index, cash_document_types_index))
            })();
        match parsed_options {
            Err(error) => Err(error),
            Ok((adjustment_index, cash_document_types_index)) => {
                let adjustment =
                    adjustment_index.map(|index| args[index].to_string_lossy().into_owned());
                let cash_document_types_path = cash_document_types_index
                    .map(|index| Path::new(&args[index]))
                    .filter(|path| *path != Path::new("-"));
                contabilidad::ctregc27::generar(
                    Path::new(&args[3]),
                    Path::new(&args[4]),
                    Path::new(&args[5]),
                    &args[6].to_string_lossy(),
                    &args[7].to_string_lossy(),
                    &args[8].to_string_lossy(),
                    adjustment.as_deref(),
                    cash_document_types_path,
                    io::stdout().lock(),
                )
            }
        }
    } else if args.get(1).is_some_and(|command| command == "daot-compras") {
        emitir_daot_compras(&args)
    } else if args.get(1).is_some_and(|command| command == "ctpdt01") {
        ejecutar_ctpdt01(&args)
    } else if args.get(1).is_some_and(|command| command == "ctpdt02") {
        ejecutar_ctpdt02(&args)
    } else if args.get(1).is_some_and(|command| command == "daot-ventas") {
        emitir_daot_ventas(&args)
    } else if args.get(1).is_some_and(|command| command == "ctpd3550") {
        emitir_ctpd3550(&args)
    } else if args.len() == 3 && args[1] == "ctpdb01" && args[2] == "plantilla-pdb" {
        contabilidad::ctpdb01::plantilla_pdb(io::stdout().lock())
    } else if args.len() == 7 && args[1] == "ctpdb01" && args[2] == "exportar-pdb" {
        contabilidad::ctpdb01::exportar_pdb(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctpdb01" && args[2] == "soles" {
        contabilidad::ctpdb01::convertir_soles(
            Path::new(&args[3]),
            Path::new(&args[4]),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctpdb01" && args[2] == "consistencia" {
        contabilidad::ctpdb01::consistencia(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctpdb01" && args[2] == "ordenar" {
        contabilidad::ctpdb01::ordenar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctpdb01" && args[2] == "buscar" {
        contabilidad::ctpdb01::buscar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctpdb01" {
        contabilidad::ctpdb01::emitir(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "ctpdb02" && args[2] == "soles" {
        contabilidad::ctpdb02::emitir_soles(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 9 && args[1] == "ctpdb02" && args[2] == "consistencia" {
        contabilidad::ctpdb02::consistencia(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctpdb02" && args[2] == "ordenar" {
        contabilidad::ctpdb02::ordenar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 10 && args[1] == "ctpdb02" && args[2] == "buscar" {
        contabilidad::ctpdb02::buscar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctpdb02" {
        contabilidad::ctpdb02::emitir(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7 && args[1] == "ctpdb04" && args[2] == "exportar" {
        contabilidad::ctpdb04::exportar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctpdb04" {
        contabilidad::ctpdb04::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "ctregc23" {
        contabilidad::ctregc23::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 8 && args[1] == "ctregc23" && args[6] == "--format81" {
        contabilidad::ctregc23::emitir_con_formato81(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            Path::new(&args[7]),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "ctregc35" {
        contabilidad::ctregc35::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "ctregc36" {
        contabilidad::ctregc36::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctregc37" {
        contabilidad::ctregc37::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 5 && args[1] == "ctcoa01" {
        contabilidad::ctcoa01::ejecutar(&args)
    } else if args.len() >= 3 && args[1] == "ctcoa02" {
        contabilidad::ctcoa02::ejecutar(&args)
    } else if args.len() >= 3 && args[1] == "ctcoa03" {
        contabilidad::ctcoa03::ejecutar(&args)
    } else if args.len() >= 2 && args[1] == "ctcoa04" {
        contabilidad::ctcoa04::ejecutar(&args)
    } else if args.len() >= 2 && args[1] == "ctcoa05" {
        contabilidad::ctcoa05::ejecutar(&args)
    } else if args.len() >= 3 && args[1] == "ctcoa06" {
        contabilidad::ctcoa06::ejecutar(&args)
    } else if args.len() == 6 && args[1] == "ctregc34" {
        contabilidad::ctregc34::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 9 && args[1] == "ctregc38" {
        contabilidad::ctregc38::emitir(
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() >= 3 && args[1] == "ctregc04" {
        ejecutar_ctregc04(&args)
    } else if args.len() >= 2 && args[1] == "ctlist14" {
        ejecutar_ctlist14(&args)
    } else if args.len() == 6 && args[1] == "ctregc44" {
        contabilidad::ctregc44::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() >= 3 && args[1] == "ctregc45" {
        ejecutar_ctregc45(&args)
    } else if args.len() >= 3 && args[1] == "ctregc28" {
        ejecutar_ctregc28(&args)
    } else if args.len() >= 3 && args[1] == "ctregc22" {
        ejecutar_ctregc22(&args)
    } else if args.len() == 5 && args[1] == "ctcomco1" {
        contabilidad::ctcomco1::emitir(
            Path::new(&args[2]),
            &args[3].to_string_lossy(),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() >= 3 && args[1] == "ctmovi12" {
        ctmovi_postings::ejecutar_ctmovi12(&args)
    } else if args.len() == 6 && args[1] == "cuentas-origen-destino" {
        emitir_cuentas_origen_destino(&args)
    } else if args[1] == "ctcost12" {
        emitir_ctcost12(&args)
    } else if args[1] == "ratios" {
        emitir_ratios(&args)
    } else if args[1] == "ctlibr101" {
        ctlibr::emitir_ctlibr101(&args)
    } else if args.len() == 7 && args[1] == "ctlibr1013" {
        ctlibr::emitir_ctlibr1013(&args)
    } else if args.len() == 7 && args[1] == "ctlibr102" {
        ctlibr::emitir_ctlibr102(&args)
    } else if args.len() == 8 && args[1] == "ctlibr103" {
        ctlibr::emitir_ctlibr103(&args)
    } else if args.len() == 3 && args[1] == "ctlibr103" && args[2] == "plantilla-rubros" {
        ctlibr::plantilla_ctlibr103()
    } else if args.len() == 9 && args[1] == "elementos-costo" {
        emitir_elementos_costo(&args)
    } else if matches!(args.len(), 12 | 13 | 14 | 15 | 16)
        && args[1] == "balance-comprobacion"
        && args[2] == "ocho"
    {
        balances::emitir_balance_comprobacion_ocho(&args)
    } else if (9..=16).contains(&args.len())
        && args[1] == "balance-comprobacion"
        && args[2] == "monedas"
    {
        balances::emitir_balance_comprobacion_monedas(&args)
    } else if matches!(args.len(), 11 | 12 | 14 | 15)
        && args[1] == "balance-comprobacion"
        && args[2] == "nivel"
    {
        emitir_balance_comprobacion_nivel(&args)
    } else if args.get(1).is_some_and(|command| command == "ctbala02") {
        emitir_ctbala02(&args)
    } else if args.len() == 11 && args[1] == "ctcobr80" {
        emitir_ctcobr80(&args)
    } else if matches!(args.len(), 11 | 12 | 15)
        && args[1] == "ctbala08"
        && args[2] == "movimientos"
    {
        emitir_ctbala08_movimientos(&args)
    } else if matches!(args.len(), 10 | 11 | 14) && args[1] == "ctbala08" && args[2] == "consulta" {
        consultar_ctbala08(&args)
    } else if matches!(args.len(), 12 | 13 | 16) && args[1] == "ctbala08" && args[2] == "explorar" {
        explorar_ctbala08(&args)
    } else if matches!(args.len(), 13 | 14 | 15 | 16 | 17 | 19) && args[1] == "ctbala08" {
        emitir_ctbala08(&args)
    } else if matches!(args.len(), 12 | 13 | 16) && args[1] == "ctbaex08" {
        emitir_ctbaex08(&args)
    } else if args.get(1).is_some_and(|command| command == "ctbala07") {
        emitir_ctbala07(&args)
    } else if args.len() == 19 && args[1] == "ctbala35" {
        emitir_ctbala35(&args)
    } else if matches!(args.len(), 8 | 9 | 11 | 12 | 14 | 15) && args[1] == "balance-comprobacion" {
        balances::emitir_balance_comprobacion(&args)
    } else if matches!(args.len(), 12 | 13)
        && args[1] == "documentos"
        && matches!(args[2].to_str(), Some("pendientes" | "saldo-anexo"))
    {
        emitir_documentos_pendientes(&args)
    } else if matches!(args.len(), 17 | 18) && args[1] == "documentos" && args[2] == "antiguedad" {
        emitir_documentos_antiguedad(&args)
    } else if matches!(args.len(), 16 | 17 | 18 | 19) && args[1] == "ctvenc02" {
        emitir_ctvenc02(&args)
    } else if args.len() == 13 && args[1] == "ctdocu02" {
        emitir_ctdocu02(&args)
    } else if args.len() == 15 && args[1] == "ctdocu03" {
        emitir_ctdocu03(&args)
    } else if args.len() == 18 && args[1] == "ctdocu04" {
        emitir_ctdocu04(&args)
    } else if args.len() == 5 && args[1] == "ctdocu19" && args[2] == "listar" {
        listar_ctdocu19(&args)
    } else if args.len() == 7 && args[1] == "ctdocu19" && args[2] == "saldos" {
        listar_saldos_ctdocu19(&args)
    } else if args.len() == 7 && args[1] == "ctdocu19" {
        consultar_ctdocu19(&args)
    } else if args.len() == 8 && args[1] == "ctdocu01" {
        emitir_ctdocu01(&args)
    } else if args.len() == 10 && args[1] == "ctdocu10" {
        emitir_ctdocu10(&args)
    } else if args.len() == 11 && args[1] == "ctdocu09" {
        emitir_ctdocu09(&args)
    } else if args.len() == 15 && args[1] == "ctdocu18" {
        emitir_ctdocu18(&args)
    } else if args.len() == 14 && args[1] == "ctdocu21" {
        emitir_ctdocu21(&args)
    } else if args.len() == 10 && args[1] == "ctdocu26" {
        emitir_ctdocu26(&args)
    } else if args.len() == 10 && args[1] == "ctcuen01" {
        emitir_ctcuen01(&args)
    } else if args.len() == 9 && args[1] == "ctcuen02" {
        emitir_ctcuen02(&args)
    } else if args.len() == 9 && args[1] == "ctcuen04" {
        emitir_ctcuen04(&args)
    } else if args.len() == 12 && args[1] == "ctdocu16" {
        emitir_ctdocu16(&args)
    } else if matches!(args.len(), 16 | 17)
        && args[1] == "documentos"
        && args[2] == "por-vencimiento"
    {
        emitir_documentos_por_vencimiento(&args)
    } else if args.len() == 3 && args[1] == "acerca" {
        acerca::mostrar(Path::new(&args[2]), io::stdout().lock())
    } else if args.len() == 3 && args[1] == "inventory" {
        inventory(Path::new(&args[2]), &mut io::stdout().lock())
    } else if args.len() == 3 && args[1] == "export-raw" {
        raw::export(Path::new(&args[2]), io::stdout().lock())
    } else if args.len() == 4 && args[1] == "export" {
        export::export(
            Path::new(&args[3]),
            &args[2].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 3 && args[1] == "areas" && args[2] == "crear" {
        contabilidad::areas::crear(io::stdout().lock())
    } else if (args.len() == 4 || args.len() == 5) && args[1] == "areas" && args[2] == "listar" {
        contabilidad::areas::consultar(
            Path::new(&args[3]),
            &args
                .get(4)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "areas" && args[2] == "agregar" {
        contabilidad::areas::agregar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "areas" && args[2] == "modificar" {
        contabilidad::areas::modificar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "areas" && args[2] == "eliminar" {
        contabilidad::areas::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 4 && args[1] == "areas" && args[2] == "importar" {
        contabilidad::areas::importar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 5 && args[1] == "areas" && args[2] == "grupos" && args[3] == "importar"
    {
        contabilidad::areas::importar_grupos(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 7 && args[1] == "areas" && args[2] == "asignar-grupo" {
        contabilidad::areas::asignar_grupo(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args
        .get(1)
        .is_some_and(|value| value == "parametros-generales")
    {
        ejecutar_parametros_generales(&args)
    } else if args.get(1).is_some_and(|value| value == "ctpara01") {
        ejecutar_ctpara01(&args)
    } else if args.get(1).is_some_and(|value| value == "ctmovi621") {
        ejecutar_ctmovi621(&args)
    } else if args.get(1).is_some_and(|value| value == "tipos-documento") {
        ejecutar_tipos_documento(&args)
    } else if args.get(1).is_some_and(|value| value == "ctdocf01") {
        ejecutar_ctdocf01(&args)
    } else if args.len() == 5
        && args[1] == "tablas-generales"
        && args[2] == "cabeceras"
        && args[3] == "importar"
    {
        contabilidad::cabeceras_tablas_generales::importar(Path::new(&args[4]), io::stdout().lock())
    } else if args.len() == 6
        && args[1] == "tablas-generales"
        && args[2] == "cabeceras"
        && args[3] == "consultar"
    {
        contabilidad::cabeceras_tablas_generales::consultar(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 7
        && args[1] == "tablas-generales"
        && args[2] == "cabeceras"
        && args[3] == "modificar-descripcion"
    {
        contabilidad::cabeceras_tablas_generales::modificar_descripcion(
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 11 && args[1] == "cttabe01" && args[2] == "crear" {
        contabilidad::cttabe01::crear(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            &args[6].to_string_lossy(),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            Path::new(&args[10]),
        )
    } else if args.len() == 7 && args[1] == "cttabe01" && args[2] == "eliminar" {
        contabilidad::cttabe01::eliminar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            &args[5].to_string_lossy(),
            Path::new(&args[6]),
        )
    } else if args.len() == 4 && args[1] == "cttabe01" && args[2] == "importar" {
        contabilidad::cttabe01::importar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 5 && args[1] == "cttabe01" && args[2] == "consultar" {
        contabilidad::cttabe01::consultar(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.len() == 6 && args[1] == "cttabe01" && args[2] == "modificar-descripcion" {
        contabilidad::cttabe01::modificar_descripcion(
            Path::new(&args[3]),
            &args[4].to_string_lossy(),
            &args[5].to_string_lossy(),
            io::stdout().lock(),
        )
    } else if args.get(1).is_some_and(|value| value == "tablas-generales") {
        ejecutar_tablas_generales(&args)
    } else if args.get(1).is_some_and(|value| value == "cttabl01") {
        contabilidad::cttabl01::run(&args)
    } else if args.get(1).is_some_and(|value| value == "ctmedi01") {
        contabilidad::ctmedi01::run(&args)
    } else if args.get(1).is_some_and(|value| value == "ctcuen05") {
        contabilidad::ctcuen05::run(&args)
    } else if args.get(1).is_some_and(|value| value == "ctfasb02") {
        contabilidad::ctfasb02::run(&args)
    } else if args.get(1).is_some_and(|value| value == "ctfasb03") {
        contabilidad::ctfasb03::run(&args)
    } else if args.get(1).is_some_and(|value| value == "ctfasb05") {
        contabilidad::ctfasb05::run(&args)
    } else if args.get(1).is_some_and(|value| value == "ctregu10") {
        contabilidad::ctregu10::run(&args)
    } else if args.get(1).is_some_and(|value| value == "cttri01") {
        contabilidad::cttri01::run(&args)
    } else if args.get(1).is_some_and(|value| value == "cttri02") {
        contabilidad::cttri02::run(&args)
    } else if args.get(1).is_some_and(|value| value == "ctgyp30") {
        contabilidad::ctgyp30::run(&args)
    } else if matches!(args.len(), 3 | 4) && args[1] == "cttabl03" {
        contabilidad::cttabl03::emitir(
            Path::new(&args[2]),
            &args
                .get(3)
                .map(|value| value.to_string_lossy())
                .unwrap_or_default(),
            io::stdout().lock(),
        )
    } else {
        eprintln!();
        eprintln!("usage:");
        eprintln!("       {COMPROBANTES_SITUACION_USAGE}");
        eprintln!("       {}", ctmovi02::USAGE);
        eprintln!("       {CTMOVI03_EXPORTAR_ADJUNTOS_USAGE}");
        eprintln!("       {CTMOVI03_CONSULTA_SQL_USAGE}");
        eprintln!("       {CTMOVI90_USAGE}");
        eprintln!("       {COMPROBANTES_COPIAR_USAGE}");
        eprintln!("       {CTCOPI07_USAGE}");
        eprintln!("       {CTCOPI07_STATE_USAGE}");
        eprintln!("       {CTCOPI07_CONVERSION_USAGE}");
        eprintln!("       {CTCOPI07_REPLACE_USAGE}");
        eprintln!("       {CTCOPI07_SOURCES_USAGE}");
        eprintln!("       {COMPROBANTES_CONVERTIR_USAGE}");
        eprintln!("       {COMPROBANTES_CONVERTIR_DETALLE_USAGE}");
        eprintln!("       {COMPROBANTES_RELACION_USAGE}");
        eprintln!("       {COMPROBANTES_BIMONEDA_USAGE}");
        eprintln!("       {COMPROBANTES_REPORTE_USAGE}");
        eprintln!("       {COMPROBANTES_TOTALES_USAGE}");
        eprintln!("       {CTMOVI26_USAGE}");
        eprintln!("       {COMPROBANTES_FALTANTES_USAGE}");
        eprintln!("       {CTMOVI14_USAGE}");
        eprintln!("       {CTMOVI04_USAGE}");
        eprintln!("       {CTMOVI06_USAGE}");
        eprintln!("       {CTVARI04_USAGE}");
        eprintln!("       {}", ctmovi60::USAGE);
        eprintln!("       {}", ctmovi60c::USAGE);
        eprintln!("       {COMPROBANTES_ELIMINAR_USAGE}");
        eprintln!("       {COMPROBANTES_CARGA_CSV_USAGE}");
        eprintln!("       {CTMOVI47_USAGE}");
        eprintln!("       {CTMOVI94_USAGE}");
        eprintln!("       {CTMOVI49_USAGE}");
        eprintln!("       {CTMOVI35_USAGE}");
        eprintln!("       {CTMOVI32_USAGE}");
        eprintln!("       {}", ctmovi40::USAGE);
        eprintln!("       {CTMOVI54_USAGE}");
        eprintln!("       {CTMOVC81_USAGE}");
        eprintln!("       {COMPROBANTES_TRANSFERIR_CSV_USAGE}");
        eprintln!("       {}", contabilidad::ctmovi33::USAGE);
        eprintln!("       {}", contabilidad::ctmovi37::USAGE);
        eprintln!("       {}", contabilidad::ctmant02::USAGE);
        eprintln!("       {COMPROBANTES_CARGAR_TRANSFERENCIA_USAGE}");
        eprintln!("       {COMPROBANTES_REGISTRAR_USAGE}");
        eprintln!("       {COMPROBANTES_REGISTRAR_AUTO_USAGE}");
        eprintln!("       {COMPROBANTES_PAGO_USAGE}");
        eprintln!("       {CTBANC01_USAGE}");
        eprintln!("       {CTBANC03_USAGE}");
        eprintln!("       {CTBANC04_USAGE}");
        eprintln!("       {CTCOMP01_USAGE}");
        eprintln!("       {CTCOND01_USAGE}");
        eprintln!("       {PARAMETROS_VENTAS_USAGE}");
        eprintln!("       {CTMOVI08_USAGE}");
        eprintln!("       {CTMOVI28_USAGE}");
        eprintln!("       {CTTABL03_USAGE}");
        eprintln!("       {CTTABL01_USAGE}");
        eprintln!("       {}", contabilidad::ctmedi01::USAGE);
        eprintln!("       {}", contabilidad::ctregu10::USAGE);
        eprintln!("       {}", contabilidad::cttri01::USAGE);
        eprintln!("       {}", contabilidad::cttri08::USAGE);
        eprintln!("       {}", contabilidad::cttri02::USAGE);
        eprintln!("       {}", ctmovi_postings::CTMOVI09_USAGE);
        eprintln!("       {}", ctmovi_postings::CTMOVI07_USAGE);
        eprintln!("       {CTMOVI41_USAGE}");
        eprintln!("       {}", ctmovi_postings::CTMOVI31_USAGE);
        eprintln!("       {CTMOVI32_USAGE}");
        eprintln!("       {}", ctmovi40::USAGE);
        eprintln!("       {CTMOVI54_USAGE}");
        eprintln!("       {}", ctmovi_postings::CTMOVI38_USAGE);
        eprintln!("       {}", ctmovi_postings::CTMOVI48_USAGE);
        eprintln!("       {}", ctmovi_postings::CTMOVI36_USAGE);
        eprintln!("       {}", ctmovi_postings::CTMOVF09_USAGE);
        eprintln!("       {}", ctmovi_postings::CTMOVI43_USAGE);
        eprintln!("       {}", ctmovi_postings::CTMOVI45_USAGE);
        eprintln!("       {}", ctmovi_postings::CTMOVI70_USAGE);
        eprintln!("       {CTCOMC01_USAGE}");
        eprintln!("       {CTREGC27_USAGE}");
        eprintln!("       contable ctcoa01 PURCHASES.csv TABLE_GENERAL.csv YYYY-MM");
        eprintln!(
            "       contable ctcoa02 inicializar | importar ARCHIVE.csv | listar ARCHIVE.csv [QUERY] | consultar ARCHIVE.csv RECORD | agregar ARCHIVE.csv ENTRY.csv | modificar ARCHIVE.csv RECORD ENTRY.csv | eliminar ARCHIVE.csv RECORD"
        );
        eprintln!(
            "       contable ctcoa03 inicializar | importar ARCHIVE.csv | listar ARCHIVE.csv [QUERY] | consultar ARCHIVE.csv RECORD | agregar ARCHIVE.csv ENTRY.csv | modificar ARCHIVE.csv RECORD ENTRY.csv | eliminar ARCHIVE.csv RECORD"
        );
        eprintln!("       contable ctcoa04 X58CPCOA.csv");
        eprintln!("       contable ctcoa05 PURCHASES.csv YYYY-MM");
        eprintln!(
            "       contable ctcoa06 inicializar | importar ARCHIVE.csv | listar ARCHIVE.csv [QUERY] | consultar ARCHIVE.csv RECORD | agregar ARCHIVE.csv ENTRY.csv | modificar ARCHIVE.csv RECORD ENTRY.csv | eliminar ARCHIVE.csv RECORD"
        );
        eprintln!("       {DAOT_COMPRAS_USAGE}");
        eprintln!("       {CTPDT01_USAGE}");
        eprintln!("       {CTPDT02_USAGE}");
        eprintln!("       {DAOT_VENTAS_USAGE}");
        eprintln!("       {CTREGC23_USAGE}");
        eprintln!("       {CTREGC35_USAGE}");
        eprintln!("       {CTREGC10_USAGE}");
        eprintln!("       {CTREGC36_USAGE}");
        eprintln!("       {CTREGC37_USAGE}");
        eprintln!("       {CTREGC34_USAGE}");
        eprintln!("       {CTREGC38_USAGE}");
        eprintln!("       {CTLIST14_USAGE}");
        eprintln!("       {CTREGC44_USAGE}");
        eprintln!("       {CTREGC45_USAGE}");
        eprintln!("       {CTREGC28_USAGE}");
        eprintln!("{CTREGC22_USAGE}");
        eprintln!("       {CTCOMCO1_USAGE}");
        eprintln!("       {}", ctmovi_postings::CTMOVI12_USAGE);
        eprintln!("       {CTBANC02_USAGE}");
        eprintln!("       {CTCHEQ02_USAGE}");
        eprintln!("       {CTCHEQ09_USAGE}");
        eprintln!("       {CTCHEQ10_USAGE}");
        eprintln!("       {}", ctelim01::USAGE.trim_start_matches("usage: "));
        eprintln!("       {}", ctlogc01::USAGE.trim_start_matches("usage: "));
        eprintln!("       {CTCHEQ04_USAGE}");
        eprintln!("       {CTCHEQ05_USAGE}");
        eprintln!("       {CTCHEQ06_USAGE}");
        eprintln!("       {CTMANB01_USAGE}");
        eprintln!("       {CTMANB04_USAGE}");
        eprintln!("       {CTMOVI05_USAGE}");
        eprintln!("       {COMPROBANTES_BANCOS_USAGE}");
        eprintln!("       {COMPROBANTES_CHEQUES_USAGE}");
        eprintln!("       {CTCHEQ01_USAGE}");
        eprintln!("       {COMPROBANTES_CHEQUES_AUTO_USAGE}");
        eprintln!("       {CTCHEQ08_USAGE}");
        eprintln!("       contable honorarios inicializar");
        eprintln!(
            "       contable cthonp01 inicializar | configurar SETTINGS.csv ACCOUNTS.csv DOCUMENT_TYPES.csv SUBJOURNALS.csv SECTION CODE VALUE"
        );
        eprintln!(
            "       contable cthonp01 eliminar SETTINGS.csv SECTION CODE | listar SETTINGS.csv ACCOUNTS.csv DOCUMENT_TYPES.csv SUBJOURNALS.csv [QUERY]"
        );
        eprintln!("       contable cthonp01 tarifas inicializar | listar RATES.csv");
        eprintln!("       contable cthonp01 tarifas importar SETTINGS.csv ANNEXES.csv CSISPEN.csv");
        eprintln!("       contable cthonp01 tarifas consultar RATES.csv 01|02 INSTITUTION");
        eprintln!(
            "       contable cthonp01 tarifas agregar SETTINGS.csv ANNEXES.csv RATES.csv ENTRY.csv"
        );
        eprintln!(
            "       contable cthonp01 tarifas modificar SETTINGS.csv ANNEXES.csv RATES.csv 01|02 INSTITUTION ENTRY.csv"
        );
        eprintln!("       contable cthonp01 tarifas eliminar RATES.csv 01|02 INSTITUTION");
        eprintln!(
            "       contable honorarios configurar SETTINGS.csv ACCOUNTS.csv DOCUMENT_TYPES.csv SUBJOURNALS.csv SECTION CODE VALUE"
        );
        eprintln!("       contable honorarios eliminar SETTINGS.csv SECTION CODE");
        eprintln!(
            "       contable honorarios listar SETTINGS.csv ACCOUNTS.csv DOCUMENT_TYPES.csv SUBJOURNALS.csv [QUERY]"
        );
        eprintln!("       contable honorarios tarifas inicializar");
        eprintln!(
            "       contable honorarios tarifas importar SETTINGS.csv ANNEXES.csv CSISPEN.csv"
        );
        eprintln!("       contable honorarios tarifas listar RATES.csv");
        eprintln!("       contable honorarios tarifas consultar RATES.csv 01|02 INSTITUTION");
        eprintln!(
            "       contable honorarios tarifas agregar SETTINGS.csv ANNEXES.csv RATES.csv ENTRY.csv"
        );
        eprintln!(
            "       contable honorarios tarifas modificar SETTINGS.csv ANNEXES.csv RATES.csv 01|02 INSTITUTION ENTRY.csv"
        );
        eprintln!("       contable honorarios tarifas eliminar RATES.csv 01|02 INSTITUTION");
        eprintln!(
            "       contable honorarios generar SETTINGS.csv ACCOUNTS.csv ANNEXES.csv DOCUMENT_TYPES.csv SUBJOURNALS.csv JOURNAL.csv RECEIPT.csv [RATES.csv|-]"
        );
        eprintln!(
            "       contable ctmovi10 generar SETTINGS.csv ACCOUNTS.csv ANNEXES.csv DOCUMENT_TYPES.csv SUBJOURNALS.csv JOURNAL.csv RECEIPT.csv [RATES.csv|-]"
        );
        eprintln!(
            "       contable cthono01 aplicar-equivalencias TABLE54.csv CTUTIL50_UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv | generar YYYYMM TABLE_GENERAL.csv ACCOUNTS.csv ANNEXES.csv JOURNAL.csv"
        );
        eprintln!(
            "       contable ctrhon01 consultar HONORARIOS.csv TODOS|ACTUAL|YYYY/MM ANNEX_CODE|-"
        );
        eprintln!(
            "       contable cthono02 listar ARCHIVE.csv YYYYMM MN|US | consultar ARCHIVE.csv DOCUMENT_DATE DOCUMENT_TYPE SERIES NUMBER | modificar ARCHIVE.csv YYYYMM MN|US DOCUMENT_DATE DOCUMENT_TYPE SERIES NUMBER ENTRY.csv"
        );
        eprintln!(
            "       contable cthono03 consultar ARCHIVE.csv DOCUMENT_DATE DOCUMENT_TYPE SERIES NUMBER | modificar ARCHIVE.csv YYYYMM MN|US DOCUMENT_DATE DOCUMENT_TYPE SERIES NUMBER ENTRY.csv"
        );
        eprintln!("       contable cthono04 generar YYYYMM COMPANY_RUC RECORDS.csv OUTPUT_DIR");
        eprintln!(
            "       contable cthono04 candidatos YYYYMM STATES.csv JOURNAL.csv ACCOUNTS.csv HONORARIOS.csv ARCHIVE.csv"
        );
        eprintln!(
            "       contable ctcuar01 inicializar | listar RECORDS.csv | consultar RECORDS.csv DOCUMENT_TYPE DOCUMENT_NUMBER | agregar RECORDS.csv ENTRY.csv | modificar RECORDS.csv DOCUMENT_TYPE DOCUMENT_NUMBER RECEIPT_TYPE SERIES NUMBER ENTRY.csv | modificar-proveedor RECORDS.csv DOCUMENT_TYPE DOCUMENT_NUMBER PROVIDER.csv | eliminar RECORDS.csv DOCUMENT_TYPE DOCUMENT_NUMBER RECEIPT_TYPE SERIES NUMBER | eliminar-proveedor RECORDS.csv DOCUMENT_TYPE DOCUMENT_NUMBER | generar YYYYMM COMPANY_RUC RECORDS.csv OUTPUT_DIR"
        );
        eprintln!(
            "       contable honorarios generar-pensiones SETTINGS.csv ACCOUNTS.csv ANNEXES.csv DOCUMENT_TYPES.csv SUBJOURNALS.csv JOURNAL.csv PENSION_RATES.csv EXCHANGE_RATES.csv PENSION_RECEIPT.csv"
        );
        eprintln!(
            "       contable ctmovi57 generar SETTINGS.csv ACCOUNTS.csv ANNEXES.csv DOCUMENT_TYPES.csv SUBJOURNALS.csv JOURNAL.csv PENSION_RATES.csv EXCHANGE_RATES.csv PENSION_RECEIPT.csv"
        );
        eprintln!("       {CTMOVI17_USAGE}");
        eprintln!(
            "       contable honorarios plame inicializar | listar RECORDS.csv | consultar RECORDS.csv DOCUMENT_TYPE DOCUMENT_NUMBER | agregar RECORDS.csv ENTRY.csv | modificar RECORDS.csv DOCUMENT_TYPE DOCUMENT_NUMBER RECEIPT_TYPE SERIES NUMBER ENTRY.csv | modificar-proveedor RECORDS.csv DOCUMENT_TYPE DOCUMENT_NUMBER PROVIDER.csv | eliminar RECORDS.csv DOCUMENT_TYPE DOCUMENT_NUMBER RECEIPT_TYPE SERIES NUMBER | eliminar-proveedor RECORDS.csv DOCUMENT_TYPE DOCUMENT_NUMBER | generar YYYYMM COMPANY_RUC RECORDS.csv OUTPUT_DIR | candidatos YYYYMM STATES.csv JOURNAL.csv ACCOUNTS.csv HONORARIOS.csv ARCHIVE.csv"
        );
        eprintln!(
            "       contable honorarios afpnet inicializar | listar RECORDS.csv [YYYYMM] | consultar RECORDS.csv YYYYMM EMPLOYEE_CODE | agregar RECORDS.csv ENTRY.csv | modificar RECORDS.csv YYYYMM EMPLOYEE_CODE ENTRY.csv | eliminar RECORDS.csv YYYYMM EMPLOYEE_CODE | generar YYYYMM COMPANY_RUC RECORDS.csv OUTPUT_DIR"
        );
        eprintln!("       {CTCUAFP1_USAGE}");
        eprintln!(
            "       contable cppagp01|tipo-pago-programa medios importar CTG.csv | importar PGP01|PGP02 PGP.csv | listar SETTINGS.csv [QUERY] | configurar SETTINGS.csv METHODS.csv PGP01|PGP02 SP|CO PROGRAM USER YYYY-MM-DD SELECTION.csv"
        );
        eprintln!(
            "       contable ctmovi25 reconstruir-saldos PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM OUTPUT_DIR [COST_CENTERS|-] [ANNEXES|-] [DOCUMENT_TYPES|-] [--general-tables GENERAL_TABLES.csv]"
        );
        eprintln!(
            "       contable ctmovi25|asientos-apertura validar PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_ACCOUNTS CLOSING_RULES OPENING_DATE [PRIOR_COST_CENTERS] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctmovi25 generar PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_ACCOUNTS CLOSING_RULES OPENING_DATE [MN|US|AMBAS]"
        );
        eprintln!(
            "       contable ctmovi25 generar PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_ACCOUNTS CLOSING_RULES OPENING_DATE MN|US|AMBAS [PRIOR_COST_CENTERS] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable asientos-apertura generar PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_ACCOUNTS CLOSING_RULES OPENING_DATE MN|US|AMBAS [PRIOR_COST_CENTERS] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctmovi25|asientos-apertura generar-por-moneda PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_ACCOUNTS CLOSING_RULES OPENING_DATE MN_OUTPUT US_OUTPUT PRIOR_COST_CENTERS|- PRIOR_ANNEXES|- PRIOR_DOCUMENT_TYPES|-"
        );
        eprintln!(
            "       contable ctmovi25|asientos-apertura generar-registrar PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_STATES CURRENT_JOURNAL CURRENT_ACCOUNTS CLOSING_RULES NUMBERING SUBJOURNALS OPENING_DATE MN|US|AMBAS PRIOR_COST_CENTERS|- PRIOR_ANNEXES|- PRIOR_DOCUMENT_TYPES|- CURRENT_COST_CENTERS|- CURRENT_ANNEXES|- CURRENT_DOCUMENT_TYPES|- JOURNAL_OUT STATES_OUT NUMBERING_OUT"
        );
        eprintln!(
            "       contable ctmovi25|asientos-apertura generar-registrar-por-moneda PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_STATES CURRENT_JOURNAL CURRENT_ACCOUNTS CLOSING_RULES NUMBERING SUBJOURNALS OPENING_DATE PRIOR_COST_CENTERS|- PRIOR_ANNEXES|- PRIOR_DOCUMENT_TYPES|- CURRENT_COST_CENTERS|- CURRENT_ANNEXES|- CURRENT_DOCUMENT_TYPES|- JOURNAL_OUT STATES_OUT NUMBERING_OUT"
        );
        eprintln!("       contable ctutil05 crear-ejercicio COMPANIES.csv CODE YYYY DATA_ROOT");
        eprintln!(
            "       contable ctutil05 copiar-modelo COMPANIES.csv CODE YYYY MODEL_CODE DATA_ROOT"
        );
        eprintln!(
            "       contable ctutil05 crear-desde-plantilla COMPANIES.csv CODE YYYY TEMPLATE_ROOT DATA_ROOT ACCOUNT_CSV|-"
        );
        eprintln!(
            "       contable ctutil05 crear-compania-pcge2020-modelo COMPANIES.csv CODE TEMPLATE_ROOT DATA_ROOT"
        );
        eprintln!(
            "       contable ctutil07 preparar STATES.csv JOURNAL.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv SOURCE_ANNEXES.csv TARGET_ANNEXES.csv YYYY-MM JOURNAL_OUT.csv STATES_OUT.csv ANNEXES_OUT.csv"
        );
        eprintln!(
            "       contable ctutil07 cargar-transferencia PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS TRANSFER_JOURNAL TRANSFER_STATES JOURNAL_OUT STATES_OUT COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|-"
        );
        eprintln!(
            "       contable ctinte03 consolidar YYYY-MM COMPANIES.csv VOUCHER_MAP.csv JOURNAL_OUT.csv STATES_OUT.csv APPLIED_MAP.csv"
        );
        eprintln!(
            "       contable ctinte04 consolidar YYYY-MM COMPANIES.csv TARGET_ACCOUNTS.csv VOUCHER_MAP.csv JOURNAL_OUT.csv STATES_OUT.csv APPLIED_MAP.csv"
        );
        eprintln!("       contable ctutil22 plantilla");
        eprintln!(
            "       contable ctutil22 listar EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv [QUERY]"
        );
        eprintln!(
            "       contable ctutil22 consultar EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv SOURCE_ACCOUNT"
        );
        eprintln!(
            "       contable ctutil22 agregar|modificar EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv SOURCE_ACCOUNT TARGET_ACCOUNT"
        );
        eprintln!(
            "       contable ctutil22 eliminar EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv SOURCE_ACCOUNT"
        );
        eprintln!("       contable ctutil50 plantilla");
        eprintln!(
            "       contable ctutil50 extraer-csv PARAMETER.csv GROUP KEY_COLUMN|- ACCOUNT_FIELD[,ACCOUNT_FIELD...]"
        );
        eprintln!(
            "       contable ctutil50 revisar REFERENCES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv"
        );
        eprintln!(
            "       contable ctutil50 actualizar REFERENCES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv"
        );
        eprintln!(
            "       contable ctutil50 aplicar-csv PARAMETER.csv UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv GROUP KEY_COLUMN|-"
        );
        eprintln!("       contable ctutil10 tablas-plantilla");
        eprintln!(
            "       contable ctutil10 validar SOURCE_DIR TABLES.csv EQUIVALENCES.csv TARGET_ACCOUNTS.csv SOURCE_CHART_PATH.csv"
        );
        eprintln!(
            "       contable ctutil10 aplicar SOURCE_DIR TABLES.csv EQUIVALENCES.csv TARGET_ACCOUNTS.csv SOURCE_CHART_PATH.csv OUTPUT_DIR"
        );
        eprintln!("       contable ctutil60 plantilla");
        eprintln!("       contable ctutil60 tablas-plantilla");
        eprintln!("       contable ctutil60 equivalencias-plantilla");
        eprintln!(
            "       contable ctutil60 extraer-csv SOURCE.csv SOURCE_TABLE KEY_COLUMN[,KEY_COLUMN...]|- ACCOUNT_FIELD[,ACCOUNT_FIELD...]"
        );
        eprintln!(
            "       contable ctutil60 verificar REFERENCES.csv [REFERENCES.csv...] PCGE2026_ACCOUNTS.csv"
        );
        eprintln!(
            "       contable ctutil60 homologar SOURCE_DIR TABLES.csv MAPPINGS.csv TARGET_ACCOUNTS.csv TARGET_CHART_PATH.csv OUTPUT_DIR"
        );
        eprintln!(
            "       contable cuentas-bancos aplicar-equivalencias BANK_ACCOUNTS.csv CTUTIL50_UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv"
        );
        eprintln!("       contable ctutil30 plantilla");
        eprintln!(
            "       contable ctutil30 validar PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_ACCOUNTS CLOSING_RULES EQUIVALENCES.csv OPENING_DATE PRIOR_COST_CENTERS|- PRIOR_ANNEXES|- PRIOR_DOCUMENT_TYPES|-"
        );
        eprintln!(
            "       contable ctutil30 generar PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_ACCOUNTS CLOSING_RULES EQUIVALENCES.csv OPENING_DATE MN|US|AMBAS PRIOR_COST_CENTERS|- PRIOR_ANNEXES|- PRIOR_DOCUMENT_TYPES|-"
        );
        eprintln!(
            "       contable ctutil30 generar-por-moneda PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_ACCOUNTS CLOSING_RULES EQUIVALENCES.csv OPENING_DATE MN_OUTPUT US_OUTPUT PRIOR_COST_CENTERS|- PRIOR_ANNEXES|- PRIOR_DOCUMENT_TYPES|-"
        );
        eprintln!(
            "       contable ctutil30 generar-registrar PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_STATES CURRENT_JOURNAL CURRENT_ACCOUNTS CLOSING_RULES EQUIVALENCES.csv NUMBERING.csv SUBJOURNALS.csv OPENING_DATE MN|US|AMBAS PRIOR_COST_CENTERS|- PRIOR_ANNEXES|- PRIOR_DOCUMENT_TYPES|- CURRENT_COST_CENTERS|- CURRENT_ANNEXES|- CURRENT_DOCUMENT_TYPES|- JOURNAL_OUT STATES_OUT NUMBERING_OUT"
        );
        eprintln!(
            "       contable ctutil30 generar-registrar-por-moneda PRIOR_PERIODS PRIOR_STATES PRIOR_JOURNAL PRIOR_ACCOUNTS PRIOR_RATES CURRENT_PERIODS CURRENT_STATES CURRENT_JOURNAL CURRENT_ACCOUNTS CLOSING_RULES EQUIVALENCES.csv NUMBERING.csv SUBJOURNALS.csv OPENING_DATE PRIOR_COST_CENTERS|- PRIOR_ANNEXES|- PRIOR_DOCUMENT_TYPES|- CURRENT_COST_CENTERS|- CURRENT_ANNEXES|- CURRENT_DOCUMENT_TYPES|- JOURNAL_OUT STATES_OUT NUMBERING_OUT"
        );
        eprintln!("       {ASIENTOS_CIERRE_GENERAR_USAGE}");
        eprintln!("       {ASIENTOS_CIERRE_GENERAR_REGISTRAR_USAGE}");
        eprintln!("       {ASIENTOS_CIERRE_REGISTRAR_GENERADO_USAGE}");
        eprintln!("       {ASIENTOS_CIERRE_REGISTRAR_MANUAL_USAGE}");
        eprintln!("       {ASIENTOS_CIERRE_VERIFICAR_USAGE}");
        eprintln!("       {CTCIER01_USAGE}");
        eprintln!("       {CTCIER02_USAGE}");
        eprintln!(
            "       contable usuarios inicializar USERS.csv | listar USERS.csv [QUERY] | consultar USERS.csv CODE | agregar USERS.csv OUT.csv CODE NAME master|supervisor|operador | modificar USERS.csv OUT.csv CODE NAME ROLE | eliminar USERS.csv OUT.csv CODE | cambiar-clave USERS.csv OUT.csv CODE | autenticar USERS.csv CODE | autorizar USERS.csv PROGRAMS.csv COMPANY_ACCESS.csv USER PROGRAM_CODE COMPANY_CODE"
        );
        eprintln!(
            "       contable ut1060|usuarios programas inicializar|listar|asignar|eliminar ... | companias inicializar|listar|consultar|asignar|modificar|eliminar ..."
        );
        eprintln!(
            "       contable asientos-fasb52 aplicar-equivalencias PARAMETERS.csv CTUTIL50_UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv | crear | importar CTG.csv | listar PARAMETERS.csv | consultar PARAMETERS.csv KEY | agregar PARAMETERS.csv KEY VALUE RATE_TYPE DESCRIPTION | modificar PARAMETERS.csv KEY VALUE RATE_TYPE DESCRIPTION | eliminar PARAMETERS.csv KEY | calcular PERIODS STATES JOURNAL ACCOUNTS RATES PARAMETERS YYYY-MM [--references ANNEXES DOCUMENT_TYPES] | generar-asiento PERIODS STATES JOURNAL ACCOUNTS RATES PARAMETERS SUBJOURNALS YYYY-MM OUTPUT_DIR [--references ANNEXES DOCUMENT_TYPES] | generar-registrar PERIODS STATES JOURNAL ACCOUNTS RATES PARAMETERS SUBJOURNALS YYYY-MM JOURNAL_OUT STATES_OUT [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctfasb01 calcular PERIODS STATES JOURNAL ACCOUNTS RATES PARAMETERS YYYY-MM [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {}", contabilidad::ctfasb02::USAGE);
        eprintln!("       {}", contabilidad::ctfasb03::USAGE);
        eprintln!("       {}", contabilidad::ctfasb05::USAGE);
        eprintln!(
            "       contable ctfasb04 generar-asiento PERIODS STATES JOURNAL ACCOUNTS RATES PARAMETERS SUBJOURNALS YYYY-MM OUTPUT_DIR [--references ANNEXES DOCUMENT_TYPES] | generar-registrar PERIODS STATES JOURNAL ACCOUNTS RATES PARAMETERS SUBJOURNALS YYYY-MM JOURNAL_OUT STATES_OUT [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {}", contabilidad::ctcuen05::USAGE);
        eprintln!("       {CTFACT_USAGE}");
        eprintln!("       {CTAJU01_USAGE}");
        eprintln!("       {CTAJU04_USAGE}");
        eprintln!("       {CTIND01_USAGE}");
        eprintln!(
            "       contable ctnume01|numeracion-comprobantes listar NUMBERING.csv [QUERY] | agregar NUMBERING.csv SUBJOURNALS.csv YYYY-MM SUBJOURNAL LAST_NUMBER | modificar NUMBERING.csv SUBJOURNALS.csv YYYY-MM SUBJOURNAL LAST_NUMBER | eliminar NUMBERING.csv SUBJOURNALS.csv YYYY-MM SUBJOURNAL | ultimo-real CTCOMC.csv YYYY-MM SUBJOURNAL"
        );
        eprintln!(
            "       contable asientos-diferencia-cambio aplicar-equivalencias PARAMETERS.csv CTUTIL50_UPDATES.csv EQUIVALENCES.csv SOURCE_ACCOUNTS.csv TARGET_ACCOUNTS.csv | crear | importar CTG.csv | listar PARAMETERS.csv | consultar PARAMETERS.csv KEY | agregar PARAMETERS.csv KEY ACCOUNT DESCRIPTION | modificar PARAMETERS.csv KEY ACCOUNT DESCRIPTION | eliminar PARAMETERS.csv KEY | generar-diferencia PERIODS STATES JOURNAL ACCOUNTS RATES PARAMETERS YYYY-MM | generar-asiento CANDIDATES JOURNAL ACCOUNTS PARAMETERS YYYY-MM-DD MN|US | generar-asientos CANDIDATES JOURNAL ACCOUNTS PARAMETERS YYYY-MM-DD OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctregu04 generar-asiento CANDIDATES JOURNAL ACCOUNTS PARAMETERS YYYY-MM-DD MN|US | generar-asientos CANDIDATES JOURNAL ACCOUNTS PARAMETERS YYYY-MM-DD OUTPUT_DIR | generar-registrar CANDIDATES PERIODS STATES JOURNAL ACCOUNTS PARAMETERS SUBJOURNALS YYYY-MM-DD JOURNAL_OUT STATES_OUT [COST_CENTERS|-] [ANNEXES|-] [DOCUMENT_TYPES|-] [AREAS|-]"
        );
        eprintln!(
            "       contable ctregu02 consultar|eliminar CANDIDATES.csv ACCOUNT ANNEX DOCUMENT_TYPE DOCUMENT_NUMBER"
        );
        eprintln!(
            "       contable ctregu03 emitir CANDIDATES.csv VOUCHER_DIR YYYY-MM ACCOUNT_START ACCOUNT_END 1|2 S|N"
        );
        eprintln!(
            "       contable ctregu01 generar-diferencia PERIODS STATES JOURNAL ACCOUNTS RATES PARAMETERS YYYY-MM [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable balance-comprobacion monedas PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM [ACCOUNT_START ACCOUNT_END] [COST_CENTERS|-] [--exchange-rate] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctbala09 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM [ACCOUNT_START ACCOUNT_END] [COST_CENTERS|-] [--exchange-rate] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {CTBALA02_USAGE}");
        eprintln!(
            "       contable balance-comprobacion nivel PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM 2|3|4 MN|US [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-]"
        );
        eprintln!(
            "       contable balance-comprobacion ocho PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {CTBALA18_USAGE}");
        eprintln!("       {CTBALA08_USAGE}");
        eprintln!("       {CTDOCU11_USAGE}");
        eprintln!("       {CTBALA08_CONSULTA_USAGE}");
        eprintln!("       {CTBALA08_EXPLORAR_USAGE}");
        eprintln!("       {CTBALA08_MOVIMIENTOS_USAGE}");
        eprintln!("       {CTBAEX08_USAGE}");
        eprintln!("       {CTCOBR80_USAGE}");
        eprintln!("       {CTBALA35_USAGE}");
        eprintln!(
            "       contable sumas-saldos PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM MN|US S|N registral|2|3|4 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable balance-general analitico PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {CTBALA34_USAGE}");
        eprintln!(
            "       contable balance-general analisis PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20 S|N [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {CTBALA14_USAGE}");
        eprintln!(
            "       contable balance-general doce-meses PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20 S|M 80|132 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {CTBALA16_USAGE}");
        eprintln!("       {CTBALA40_USAGE}");
        eprintln!("       {CTBALA27_USAGE}");
        eprintln!(
            "       contable ctbala03 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 10|20|31 S|N S|N S|N S|N dos-columnas|continuo S|N es|en [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {CTVARI06_USAGE}");
        eprintln!("       {CTBALA04_USAGE}");
        eprintln!("       {CTBALA10_USAGE}");
        eprintln!("       {CTGRAF01_USAGE}");
        eprintln!("       {CTPRES11_USAGE}");
        eprintln!("       {CTPRES30_USAGE}");
        eprintln!(
            "       {}",
            CTPRES30_USAGE.replace("ctpres30", contabilidad::ctpres31::LEGACY_COMMAND)
        );
        eprintln!("       {CTPRES13_USAGE}");
        eprintln!("       {CTPRES15_USAGE}");
        eprintln!("       {CTPRES16_USAGE}");
        eprintln!("       {CPPROA01_USAGE}");
        eprintln!("       {CTPROA05_USAGE}");
        eprintln!("       {CTPRES12_USAGE}");
        eprintln!("       {CTPCDCB_USAGE}");
        eprintln!("       {CTPRES17_USAGE}");
        eprintln!("       {CTPRES40_USAGE}");
        eprintln!(
            "       contable ganancias-perdidas mes-acumulado PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 11|13|21|23 mes|acumulado|ambos [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ganancias-perdidas rubros PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 11|13|21|23 mes|acumulado|ambos [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ganancias-perdidas historico-ajustado PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS ADJUSTMENTS YYYY-MM MN|US 11|13|21|23 mes|acumulado|ambos S|N es|en [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {}", contabilidad::ctgyp02::USAGE);
        eprintln!(
            "       contable ganancias-perdidas analisis PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US 11|13|21|23 S|N [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctgyp01 emitir PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US [11|13|21|23] mes|acumulado|ambos [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctgyp05 emitir PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US [11|13|21|23] S|N [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctgyp07 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS INITIAL_YYYY-MM FINAL_YYYY-MM MN|US funcion|naturaleza 80|132 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctgyp03 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS INITIAL_YYYY-MM FINAL_YYYY-MM MN|US funcion|naturaleza 80|132 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES] (compatibility alias)"
        );
        eprintln!(
            "       contable ctgyp13 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS GENERAL_TABLES COST_CENTERS YYYY-MM MN|US funcion|naturaleza estandar|alternativo LINE mes|acumulado|ambos [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctgyp70 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS INITIAL_YYYY-MM FINAL_YYYY-MM MN|US REPORT_TITLE funcion|naturaleza estandar|alternativo centro|titulo CENTER_START CENTER_END mensual|acumulado centro-cuenta|cuenta-centro [--titles GENERAL_TABLES] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {}", contabilidad::ctgyp30::USAGE);
        eprintln!("       {}", contabilidad::ctgyp09::USAGE);
        eprintln!("       {}", contabilidad::ctgyp10::USAGE);
        eprintln!("       {}", contabilidad::ctgyp11::USAGE);
        eprintln!("       {}", contabilidad::ctcost90::USAGE);
        eprintln!("       {CTGYP15B_USAGE}");
        eprintln!(
            "       contable ctgyp08 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS GENERAL_TABLES COST_CENTERS YYYY-MM MN|US funcion|naturaleza estandar|alternativo LINE mes|acumulado|ambos [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctlist10 emitir PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctlist11 emitir PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS YYYY-MM MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctlist12 emitir PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS INITIAL_YYYY-MM FINAL_YYYY-MM MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctcost07 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS YYYY-MM MN|US CENTER_START CENTER_END [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctmayo02 JOURNAL ACCOUNTS STATES|- MN|US ACCOUNT_START ACCOUNT_END principal|movimientos S|N [--references COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|-]"
        );
        eprintln!("       {CTMAYO06_USAGE}");
        eprintln!("       {CTMAYO07_USAGE}");
        eprintln!(
            "       contable ctmayo01 JOURNAL ACCOUNTS STATES|- ACCOUNT_START ACCOUNT_END principal|movimientos S|N YYYY-MM-DD|- [COST_CENTERS|-] [--references ANNEXES|- DOCUMENT_TYPES|-]"
        );
        eprintln!(
            "       contable ctmayo40 JOURNAL ACCOUNTS STATES COST_CENTERS SUBJOURNALS YYYY-MM_START YYYY-MM_END ACCOUNT_START ACCOUNT_END principal|movimientos [--balances CTBALH.csv] [--references ANNEXES|- DOCUMENT_TYPES|-]"
        );
        eprintln!(
            "       contable ctdocu30 JOURNAL STATES ACCOUNTS GENERAL_TABLES|- ANNEXES|- YYYY-MM-DD_START YYYY-MM-DD_END anexo|centro-costo|tipo-ingreso datos|resumen principal|movimientos|ambas [--cuentas START END] [--anexo TYPE START END] [--incluir-sin-anexo] [--anexo-referencia TYPE START END] [--centros START END] [--areas START END] [--tipo-ingreso CODE|-] [--formato-ingreso START END]"
        );
        eprintln!(
            "       contable ctbalc01 JOURNAL ACCOUNTS YYYY-MM MN|US [--incluir-movimientos] [--balances CTBALH.csv]"
        );
        eprintln!(
            "       contable ctbalc01 detalle JOURNAL ACCOUNTS YYYY-MM MN|US ACCOUNT [--annexes ANNEXES.csv] [--tables GENERAL-TABLES.csv]"
        );
        eprintln!(
            "       contable ctbalc01 anexos JOURNAL ACCOUNTS YYYY-MM MN|US ACCOUNT [--incluir-movimientos] [--annexes ANNEXES.csv]"
        );
        eprintln!(
            "       contable ctbalc13 detalle JOURNAL ACCOUNTS YYYY-MM MN|US ACCOUNT ANNEX_TYPE ANNEX [--annexes ANNEXES.csv] [--tables GENERAL-TABLES.csv]"
        );
        eprintln!(
            "       contable ctbalc13 resultados JOURNAL ACCOUNTS YYYY-MM MN|US 02|03 acumulado|mensual ACCOUNT ANNEX_TYPE ANNEX [COST_CENTER for route 03] [--annexes ANNEXES.csv] [--tables GENERAL-TABLES.csv]"
        );
        eprintln!(
            "       contable ctbalc14 detalle JOURNAL ACCOUNTS YYYY-MM MN|US balance|results|results-by-center ACCOUNT ANNEX_TYPE ANNEX DOCUMENT_TYPE DOCUMENT_NUMBER [--annexes ANNEXES.csv] [--tables GENERAL-TABLES.csv]"
        );
        eprintln!(
            "       contable ctbalc16 detalle CTCOMC.csv CTCOMD.csv UTFREC.csv|- SUBJOURNAL VOUCHER"
        );
        eprintln!(
            "       contable ctbalc17 detalle CTCOMD.csv CTPLAN.csv|- CTANEX.csv|- CTTABL.csv|- SUBJOURNAL VOUCHER SEQUENCE"
        );
        eprintln!(
            "       contable ctbalc18 detalle JOURNAL ACCOUNTS YYYY-MM MN|US ACCOUNT ANNEX_TYPE ANNEX [--annexes ANNEXES.csv]"
        );
        eprintln!(
            "       contable ctbalc18 resultados JOURNAL ACCOUNTS YYYY-MM MN|US 02|03 acumulado|con-saldo-inicial ACCOUNT ANNEX_TYPE ANNEX [COST_CENTER for route 03] [--annexes ANNEXES.csv]"
        );
        eprintln!(
            "       contable ctbalh11 CTPLAN INITIAL_YYYY-MM FINAL_YYYY-MM MN|US ACCOUNT_FROM ACCOUNT_TO [--saldo-inicial] CTBALH.csv [CTBALH.csv ...] [--cierre YEAR CTCOMC.csv CTCOMD.csv ...]"
        );
        eprintln!(
            "       contable ctbala07 JOURNAL ACCOUNTS STATES YYYY-MM MN|US mensual|acumulado [--incluir-cuentas-orden] [--balances CTBALH.csv --tables CTTABL.csv [--resultado funcion|naturaleza]]"
        );
        eprintln!(
            "       contable ctmayo03 JOURNAL ACCOUNTS ANNEXES YYYY-12 ACCOUNT_START ACCOUNT_END [--references COST_CENTERS|- DOCUMENT_TYPES|-]"
        );
        eprintln!(
            "       contable ctmayo04 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM_START YYYY-MM_END 2|3|8 MN|US [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctmayo05 JOURNAL ACCOUNTS STATES|- MN|US ACCOUNT_START ACCOUNT_END principal|movimientos|ambas S|N YYYY-MM-DD|- [--references COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|-]"
        );
        eprintln!(
            "       contable costos centro-rubro-cuenta PERIODS STATES JOURNAL ACCOUNTS FORMATS RATES YYYY-MM MN|US COST_CENTERS CENTER_START CENTER_END rubro|cuenta [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctcost05 PERIODS STATES JOURNAL ACCOUNTS RATES COST_CENTERS YYYY-MM MN|US CENTER_START CENTER_END S|N [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctdiar02 JOURNAL ACCOUNTS SUBJOURNALS MN|US SUBJOURNAL_START SUBJOURNAL_END principal|movimientos S|N S|N [STATES|-]"
        );
        eprintln!(
            "       contable ctdocu13 emitir PERIODS STATES JOURNAL ACCOUNTS RATES SUBJOURNALS YYYY-MM SUBJOURNAL VOUCHER_START VOUCHER_END 1|2 [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable estado-cuenta documento STATES JOURNAL ACCOUNTS ANNEXES DOCUMENT_TYPES DOC_TYPE_START DOC_NUMBER_START DOC_TYPE_END DOC_NUMBER_END ACCOUNT_START ACCOUNT_END ANNEX_START|- ANNEX_END|- DATE_START DATE_END principal|movimiento S|N S|N"
        );
        eprintln!("       {CTANAC01_USAGE}");
        eprintln!("       {CTDOCU05_USAGE}");
        eprintln!("       {CTDOCU08_USAGE}");
        eprintln!(
            "       contable estado-cuenta anexo-bimoneda STATES JOURNAL ACCOUNTS ANNEXES ANNEX_TYPE ANNEX_START|- ANNEX_END|- DATE_START DATE_END principal|movimiento"
        );
        eprintln!(
            "       contable estado-cuenta anexo STATES JOURNAL ACCOUNTS ANNEXES MN|US ANNEX_TYPE ANNEX_START|- ANNEX_END|- DATE_START DATE_END principal|movimiento"
        );
        eprintln!("       {CTANAC02_USAGE}");
        eprintln!("       {CTANAC04_USAGE}");
        eprintln!("       {CTANAC05_USAGE}");
        eprintln!("       {CTANAC06_USAGE}");
        eprintln!("       {CTANRE01_USAGE}");
        eprintln!("       {CTANRE02_USAGE}");
        eprintln!("       {CTANRE03_USAGE}");
        eprintln!("       {CTDOCU18_USAGE}");
        eprintln!("       {CTDOCU21_USAGE}");
        eprintln!("       {CTDOCU26_USAGE}");
        eprintln!("       contable ctdiar03 JOURNAL ACCOUNTS MN|US 2|3|8");
        eprintln!(
            "       contable ctdiar04 JOURNAL ACCOUNTS SUBJOURNALS MN|US START END 2|3|8 S|N YYYY-MM-DD|-"
        );
        eprintln!("       {CTDIAR05_USAGE}");
        eprintln!(
            "       contable ctlibr51 JOURNAL ACCOUNTS SUBJOURNALS STATES|- MN|US START END principal|movimientos S|N S|N S|N YYYY-MM-DD|-"
        );
        eprintln!(
            "       contable ctlibr52 PERIODS JOURNAL ACCOUNTS SUBJOURNALS YYYY-MM MN|US START END"
        );
        eprintln!(
            "       contable ctlibr32 PERIODS STATES JOURNAL ACCOUNTS RATES BANK_ACCOUNTS YYYY-MM ACCOUNT_START ACCOUNT_END MN|US S|N [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctlibr33 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US S|N RESUMEN|DETALLADO [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr34 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US S|N RESUMEN|DETALLADO [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr35 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US S|N RESUMEN|DETALLADO [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr36 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US S|N RESUMEN|DETALLADO [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr89 emitir PERIODS STATES JOURNAL ACCOUNTS RATES INTANGIBLE_ACCOUNTS INTANGIBLE_TYPES INTANGIBLES YYYY-MM ANNEX_START ANNEX_END MN|US [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr89 cuentas crear | listar CONFIG.csv ACCOUNTS.csv | consultar CONFIG.csv 01|02 ACCOUNTS.csv | agregar CONFIG.csv 01|02 ACCOUNT ACCOUNTS.csv | modificar CONFIG.csv 01|02 ACCOUNT ACCOUNTS.csv | eliminar CONFIG.csv 01|02"
        );
        eprintln!(
            "       contable ctlibr311 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US S|N [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr312 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US S|N RESUMEN|DETALLADO [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr313 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US S|N RESUMEN|DETALLADO [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr314 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr315 PERIODS STATES JOURNAL ACCOUNTS RATES CONFIGURATION YYYY-MM MN|US [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr315 configuracion crear | listar CONFIG.csv ACCOUNTS.csv | consultar CONFIG.csv ACCOUNT ACCOUNTS.csv | agregar CONFIG.csv ACCOUNT 2|3 ACCOUNTS.csv | modificar CONFIG.csv CURRENT_ACCOUNT ACCOUNT 2|3 ACCOUNTS.csv | eliminar CONFIG.csv ACCOUNT"
        );
        eprintln!(
            "       contable ctlibr317 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM MN|US S|N [COST_CENTERS|-] [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctlibr316 PERIODS STATES JOURNAL ACCOUNTS RATES CAPITAL_CONFIG SHAREHOLDERS SHARE_TYPES YYYY MN|US [COST_CENTERS|-] --references ANNEXES DOCUMENT_TYPES"
        );
        eprintln!(
            "       contable ctlibr316 configuracion capital crear | listar CAPITAL.csv | consultar CAPITAL.csv YEAR | agregar CAPITAL.csv YEAR NOMINAL_VALUE SUBSCRIBED PAID SHAREHOLDER_COUNT | modificar CAPITAL.csv CURRENT_YEAR YEAR NOMINAL_VALUE SUBSCRIBED PAID SHAREHOLDER_COUNT | eliminar CAPITAL.csv YEAR"
        );
        eprintln!(
            "       contable ctlibr316 configuracion accionistas crear | listar SHAREHOLDERS.csv ANNEXES.csv SHARE_TYPES.csv | consultar SHAREHOLDERS.csv ANNEX_CODE ANNEXES.csv SHARE_TYPES.csv | agregar SHAREHOLDERS.csv ANNEX_CODE SHARE_TYPE SHARE_COUNT ANNEXES.csv SHARE_TYPES.csv | modificar SHAREHOLDERS.csv CURRENT_ANNEX NEW_ANNEX SHARE_TYPE SHARE_COUNT ANNEXES.csv SHARE_TYPES.csv | eliminar SHAREHOLDERS.csv ANNEX_CODE"
        );
        eprintln!(
            "       contable ctlibr61 JOURNAL ACCOUNTS PERIODS STATES|- MN|US ACCOUNT_START ACCOUNT_END principal|movimientos S|N S|N YYYY-MM-DD|-"
        );
        eprintln!(
            "       contable ctlibr11 PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM ACCOUNT_START ACCOUNT_END MN|US principal|movimientos S|N S|N YYYY-MM-DD|- S|N"
        );
        eprintln!(
            "       contable ctlibr12 PERIODS STATES JOURNAL ACCOUNTS RATES BANK_ACCOUNTS YYYY-MM BANK_CODE principal|movimientos S|N S|N YYYY-MM-DD|- [--references ANNEXES|- DOCUMENT_TYPES|-]"
        );
        eprintln!(
            "       contable ctple11 CTLIBR11.csv MOVEMENT_MAP.csv GENERAL_TABLES.csv RUC MN|US OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctple12 CTLIBR12.csv MOVEMENT_MAP.csv GENERAL_TABLES.csv RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctregb01 STATES JOURNAL ACCOUNTS YYYY-MM CASH_ACCOUNT MN|US principal|movimientos|ambas S|N"
        );
        eprintln!(
            "       contable ctregb02 STATES JOURNAL ACCOUNTS COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- YYYY-MM ACCOUNT_START ACCOUNT_END MN|US|XX principal|movimientos|ambas 1|2 S|N"
        );
        eprintln!(
            "       contable ctregb03 STATES JOURNAL ACCOUNTS COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- YYYY-MM ACCOUNT_START ACCOUNT_END MN|US|XX principal|movimientos|ambas SUMMARY:S|N PRINT_DATE:S|N EXTENDED_COMPANY:S|N"
        );
        eprintln!(
            "       contable ctregb04 STATES JOURNAL ACCOUNTS COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- YYYY-MM ACCOUNT_START ACCOUNT_END MN|US|XX principal|movimientos|ambas 1|2 S|N"
        );
        eprintln!("       contable ctcuar06 importar PLANILLA.DBF GENERAL_TABLES.csv");
        eprintln!(
            "       contable ctanex07 cargar SOURCE_CAN.DBF CURRENT_ANNEXES.csv ANNEX_TYPES.csv OUTPUT_DIR [cp1252|cp850]"
        );
        eprintln!(
            "       contable ctanex07 cargar-csv SOURCE_ANNEXES.csv CURRENT_ANNEXES.csv OUTPUT_DIR"
        );
        eprintln!("       contable ctanex08 plantilla");
        eprintln!("       contable ctanex08 validar SOURCE.csv CURRENT.csv ANNEX_TYPES.csv");
        eprintln!(
            "       contable ctanex08 importar SOURCE.csv CURRENT.csv ANNEX_TYPES.csv OUTPUT_DIR"
        );
        eprintln!("       contable ctanex01 plantilla-carga");
        eprintln!(
            "       contable ctanex01 importar-csv SOURCE.csv ANNEXES.csv ANNEX_TYPES.csv GENERAL_TABLES.csv"
        );
        eprintln!("       contable ctanex01 prestadores listar|modificar ...");
        eprintln!("       contable ctanex01 personas listar ANNEXES.csv");
        eprintln!(
            "       contable ctanex01 personas modificar ANNEXES.csv TYPE CODE PERSON_TYPE PATERNAL_SURNAME MATERNAL_SURNAME GIVEN_NAMES DOCUMENT_TYPE DOCUMENT_NUMBER NATIONALITY NATIONAL_FOREIGN_TYPE_CODE TAX_RESIDENCY_STATUS"
        );
        eprintln!("       {CTANEX03_USAGE}");
        eprintln!(
            "       contable ctanex06 ANNEXES.csv ANNEX_TYPES.csv TYPE|- codigo|nombre 1|2 S|N"
        );
        eprintln!("       contable ctfluj01 actividades importar TABLE_GENERAL.csv");
        eprintln!("       contable ctfluj01 rubros crear");
        eprintln!(
            "       contable ctfluj01 rubros importar RUBRICS.csv RUBRIC_AREAS.csv ACTIVITIES.csv AREAS.csv"
        );
        eprintln!(
            "       contable ctfluj01 rubros agregar|modificar FLOW.csv ACTIVITIES.csv CODE NAME ACTIVITY SIGN"
        );
        eprintln!("       contable ctfluj01 rubros eliminar FLOW.csv CODE");
        eprintln!(
            "       contable ctfluj01 rubros listar FLOW.csv ACTIVITIES.csv codigo|descripcion [QUERY]"
        );
        eprintln!("       contable ctfluj01 rubros consultar FLOW.csv ACTIVITIES.csv CODE");
        eprintln!(
            "       contable ctfluj02 areas asignar FLOW.csv AREAS.csv RUBRIC AREA [DESCRIPTION]"
        );
        eprintln!(
            "       contable ctfluj02 areas modificar FLOW.csv AREAS.csv RUBRIC AREA DESCRIPTION"
        );
        eprintln!("       contable ctfluj02 areas eliminar FLOW.csv RUBRIC AREA");
        eprintln!("       contable ctfluj02 areas listar FLOW.csv RUBRIC");
        eprintln!(
            "       contable ctfluj03 STATES.csv JOURNAL.csv ACCOUNTS.csv COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- FLOW.csv ACTIVITIES.csv YYYY-MM MN|US conasev|318 acumulado|mes COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N) SHOW_CODES(S|N)"
        );
        eprintln!("       contable ctpatn01 crear");
        eprintln!("       contable ctpatn01 importar LEGACY_ITEMS.csv ACCOUNTS.csv");
        eprintln!(
            "       contable ctpatn01 agregar ITEMS.csv ACCOUNTS.csv CODE DESCRIPTION ACCOUNT"
        );
        eprintln!(
            "       contable ctpatn01 modificar ITEMS.csv ACCOUNTS.csv CODE OLD_ACCOUNT DESCRIPTION NEW_ACCOUNT"
        );
        eprintln!("       contable ctpatn01 eliminar ITEMS.csv CODE ACCOUNT");
        eprintln!("       contable ctpatn01 consultar ITEMS.csv CODE");
        eprintln!("       contable ctpatn01 listar ITEMS.csv [QUERY]");
        eprintln!(
            "       contable ctpatn03 STATES.csv JOURNAL.csv ACCOUNTS.csv COST_CENTERS|- ANNEXES.csv DOC_TYPES|- EQUITY_ITEMS.csv GENERAL_TABLES.csv YYYY-MM MN|US conasev|3.19 COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)"
        );
        eprintln!(
            "       contable ctdiar06 JOURNAL ACCOUNTS SUBJOURNALS SUBJOURNAL comprobante|fecha RANGE_START RANGE_END cuenta|cuenta-anexo|cuenta-anexo-centro"
        );
        eprintln!("       contable ctple531|ctplm531|ctplea11 crear > OMISSIONS.csv");
        eprintln!("       contable ctple531|ctplm531|ctplea11 listar OMISSIONS.csv [REPORT_MONTH]");
        eprintln!(
            "       contable ctple531|ctplm531|ctplea11 agregar OMISSIONS.csv JOURNAL.csv SUBJOURNALS.csv REPORT_MONTH SUBJOURNAL VOUCHER REAL_DATE REAL_PERIOD|-"
        );
        eprintln!(
            "       contable ctple531|ctplm531|ctplea11 eliminar OMISSIONS.csv REPORT_MONTH SUBJOURNAL VOUCHER"
        );
        eprintln!("       contable ctcpl510 crear > SALES_ADDITIONALS.csv");
        eprintln!("       contable ctcpl510 listar SALES_ADDITIONALS.csv [DECLARATION_PERIOD]");
        eprintln!("       contable ctcpl510 buscar SALES_ADDITIONALS.csv QUERY");
        eprintln!(
            "       contable ctcpl510 consultar|eliminar SALES_ADDITIONALS.csv DECLARATION_PERIOD VOUCHER_SUBJOURNAL VOUCHER SEQUENCE_TYPE SEQUENCE"
        );
        eprintln!("       contable ctcpl510 agregar|modificar SALES_ADDITIONALS.csv ENTRY.csv");
        eprintln!("       contable ctplec01|ctple501 crear > SALES_ADDITIONALS.csv");
        eprintln!(
            "       contable ctplec01|ctple501 listar SALES_ADDITIONALS.csv [DECLARATION_PERIOD]"
        );
        eprintln!("       contable ctplec01|ctple501 buscar SALES_ADDITIONALS.csv QUERY");
        eprintln!(
            "       contable ctplec01|ctple501 consultar|eliminar SALES_ADDITIONALS.csv DECLARATION_PERIOD VOUCHER_SUBJOURNAL VOUCHER SEQUENCE_TYPE SEQUENCE"
        );
        eprintln!(
            "       contable ctplec01|ctple501 agregar|modificar SALES_ADDITIONALS.csv ENTRY.csv"
        );
        eprintln!("       contable ctcpl530 crear > PURCHASE_ADDITIONALS.csv");
        eprintln!("       contable ctcpl530 listar PURCHASE_ADDITIONALS.csv [RECTIFIED_PERIOD]");
        eprintln!("       contable ctcpl530 buscar PURCHASE_ADDITIONALS.csv QUERY");
        eprintln!(
            "       contable ctcpl530 consultar|eliminar PURCHASE_ADDITIONALS.csv RECTIFIED_PERIOD ORIGINAL_SUBJOURNAL ORIGINAL_VOUCHER SEQUENCE_TYPE SEQUENCE"
        );
        eprintln!("       contable ctcpl530 agregar|modificar PURCHASE_ADDITIONALS.csv ENTRY.csv");
        eprintln!("       contable ctplec03|ctple503 crear > PURCHASE_ADDITIONALS.csv");
        eprintln!(
            "       contable ctplec03|ctple503 listar PURCHASE_ADDITIONALS.csv [RECTIFIED_PERIOD]"
        );
        eprintln!("       contable ctplec03|ctple503 buscar PURCHASE_ADDITIONALS.csv QUERY");
        eprintln!(
            "       contable ctplec03|ctple503 consultar|eliminar PURCHASE_ADDITIONALS.csv RECTIFIED_PERIOD ORIGINAL_SUBJOURNAL ORIGINAL_VOUCHER SEQUENCE_TYPE SEQUENCE"
        );
        eprintln!(
            "       contable ctplec03|ctple503 agregar|modificar PURCHASE_ADDITIONALS.csv ENTRY.csv"
        );
        eprintln!("       contable ctregv12 crear > SALES_REGISTER.csv");
        eprintln!("       contable ctregv12 listar SALES_REGISTER.csv");
        eprintln!("       contable ctregv12 buscar SALES_REGISTER.csv QUERY");
        eprintln!(
            "       contable ctregv12 consultar SALES_REGISTER.csv DOCUMENT_TYPE SERIES DOCUMENT_NUMBER"
        );
        eprintln!(
            "       contable ctregv12 modificar SALES_REGISTER.csv DOCUMENT_TYPE SERIES DOCUMENT_NUMBER ENTRY.csv"
        );
        eprintln!(
            "       contable ctregv14 consultar SALES_REGISTER.csv DOCUMENT_TYPE SERIES DOCUMENT_NUMBER"
        );
        eprintln!(
            "       contable ctregv14 modificar SALES_REGISTER.csv DOCUMENT_TYPE SERIES DOCUMENT_NUMBER ENTRY.csv"
        );
        eprintln!(
            "       contable ctregv11 JOURNAL RECEIVABLE_ACCOUNTS SALES_DOCUMENTS SALES_SUBJOURNALS SALES_ACCOUNTS YYYY-MM normal|adjusted|none CENTS_ADJUSTMENT|- STATES [SALES_SETTINGS|-]"
        );
        eprintln!(
            "       contable ctregv13 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) SUBJOURNAL_SUMMARY(S|N) COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)"
        );
        eprintln!(
            "       contable ctregv15 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) PRINT_VOUCHER_NUMBER(S|N) PRINT_DATETIME(S|N) SUBJOURNAL_SUMMARY(S|N) COMPANY"
        );
        eprintln!(
            "       contable ctregv16 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) COMPANY"
        );
        eprintln!(
            "       contable ctregv17 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)"
        );
        eprintln!(
            "       contable ctregv18 SALES_REGISTER.csv YYYY-MM ORDER(1-6) TOTAL_BY_DATE(S|N) PRINT_VOUCHER_NUMBER(S|N) PRINT_DATETIME(S|N) COMPANY"
        );
        eprintln!(
            "       contable ctregv19 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) PRINT_DATETIME(S|N) COMPANY"
        );
        eprintln!(
            "       contable ctregv20 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) COMPANY"
        );
        eprintln!(
            "       contable ctregv21 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)"
        );
        eprintln!(
            "       contable ctregv33 SALES_REGISTER.csv YYYY-MM MN|US ORDER(1-5) TOTAL_BY_DATE(S|N) SUBJOURNAL_SUMMARY(S|N) COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)"
        );
        eprintln!(
            "       contable ctlist13 MN|US YYYY-MM_START YYYY-MM_END SALES_REGISTER.csv... (one archive per month, in order)"
        );
        eprintln!(
            "       contable ventas-por-cliente MN|US YYYY-MM_START YYYY-MM_END SALES_REGISTER.csv... (one archive per month, in order)"
        );
        eprintln!(
            "       contable ctpd3550 YYYY RUC SALES_01.csv ... SALES_12.csv (use - for a missing month)"
        );
        eprintln!("       {CTPDB01_USAGE}");
        eprintln!("       {CTPDB02_USAGE}");
        eprintln!("       {CTPDB04_USAGE}");
        eprintln!("       contable reportes historial DIRECTORY");
        eprintln!(
            "       contable ctcpl514 SALES_REGISTER.csv VOUCHER_MAP.csv SALES_ADDITIONS.csv YYYY-MM RUC OUTPUT_DIR [GENERAL|RER]"
        );
        eprintln!(
            "       contable ctple514 SALES_REGISTER.csv VOUCHER_MAP.csv SALES_ADDITIONS.csv YYYY-MM RUC OUTPUT_DIR [GENERAL|RER]"
        );
        eprintln!(
            "       contable ctplec11 SALES_REGISTER.csv VOUCHER_MAP.csv SALES_ADDITIONS.csv YYYY-MM RUC OUTPUT_DIR [GENERAL|RER]"
        );
        eprintln!(
            "       contable ctple515 SALES_REGISTER.csv VOUCHER_MAP.csv SALES_ADDITIONS.csv YYYY-MM RUC OUTPUT_DIR [GENERAL|RER]"
        );
        eprintln!(
            "       contable ctcpl514-simplificado SALES_REGISTER.csv VOUCHER_MAP.csv SALES_ADDITIONS.csv YYYY-MM RUC OUTPUT_DIR [GENERAL|RER]"
        );
        eprintln!(
            "       contable ctcpl533 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv VOUCHER_MAP.csv PLE_METADATA.csv YYYY-MM MN|US RUC OUTPUT_DIR [--journal JOURNAL.csv --accounts ACCOUNTS.csv]"
        );
        eprintln!(
            "       contable ctlib581 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv VOUCHER_MAP.csv PLE_METADATA.csv YYYY-MM MN|US RUC OUTPUT_DIR [--journal JOURNAL.csv --accounts ACCOUNTS.csv]"
        );
        eprintln!(
            "       contable ctplec33 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv VOUCHER_MAP.csv PLE_METADATA.csv YYYY-MM MN|US RUC OUTPUT_DIR [--journal JOURNAL.csv --accounts ACCOUNTS.csv]"
        );
        eprintln!(
            "       contable ctlibr82 inicializar | preparar-ctgnd CTGND.csv YYYY-MM [CTLIBC82.csv]"
        );
        eprintln!("       contable ctlibr82 emitir PLE82.csv YYYY-MM RUC OUTPUT_DIR");
        eprintln!("       contable ctrgnd03 emitir PLE82.csv YYYY-MM RUC OUTPUT_DIR");
        eprintln!("       contable ctlibc82 inicializar | plantilla");
        eprintln!("       contable ctlibc82 listar CTLIBC82.csv YYYY-MM");
        eprintln!("       contable ctlibc82 consultar CTLIBC82.csv YYYY-MM ORIGINAL_PERIOD");
        eprintln!("         ORIGINAL_VOUCHER DOCUMENT_TYPE DOCUMENT_NUMBER");
        eprintln!("       contable ctlibc82 agregar CTLIBC82.csv ENTRY.csv YYYY-MM");
        eprintln!("       contable ctlibc82 modificar CTLIBC82.csv ENTRY.csv YYYY-MM");
        eprintln!("         ORIGINAL_PERIOD ORIGINAL_VOUCHER DOCUMENT_TYPE DOCUMENT_NUMBER");
        eprintln!("       contable ctlibc82 eliminar CTLIBC82.csv YYYY-MM ORIGINAL_PERIOD");
        eprintln!("         ORIGINAL_VOUCHER DOCUMENT_TYPE DOCUMENT_NUMBER");
        eprintln!("       {CTRGND01_USAGE}");
        eprintln!("       {CTRGND02_USAGE}");
        eprintln!(
            "       contable ctcpl534 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv VOUCHER_MAP.csv PLE_METADATA.csv YYYY-MM MN|US 8.1|8.3 GENERAL|RER RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctlib582 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv VOUCHER_MAP.csv PLE_METADATA.csv YYYY-MM MN|US GENERAL|RER RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctcpl535 PURCHASE_REGISTER.csv PURCHASE_ADDITIONS.csv YYYY-MM MN|US ORDER(1-6)"
        );
        eprintln!(
            "       contable ctdetr01|ctdetra01 migrar GENERAL_TABLES.csv ACCOUNTS.csv ANNEXES.csv VOUCHER_DETAILS.csv OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctback01 crear DATASET_DIR BACKUP.zip | crear-lote SELECTION.csv NEW_BACKUP_DIR | verificar BACKUP.zip | restaurar BACKUP.zip NEW_DATASET_DIR"
        );
        eprintln!(
            "       contable transferir-configuracion exportar BUNDLE_DIR ACCOUNTS.csv ANNEXES.csv EXCHANGE_RATES.csv GENERAL_TABLES.csv | verificar BUNDLE_DIR | cargar BUNDLE_DIR NEW_DATASET_DIR"
        );
        eprintln!("       {}", contabilidad::ctmant02::USAGE);
        eprintln!(
            "       contable ctplec22 SALES_REGISTER.csv SALES_ADDITIONALS.csv YYYY-MM MN|US ORDER(1,2,4,5) TOTAL_BY_DATE(S|N) SUBJOURNAL_SUMMARY(S|N) COMPANY EXTENDED_COMPANY|- USE_EXTENDED(S|N)"
        );
        eprintln!(
            "       contable ctple51 JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP YYYY-MM MN|US PLAN_CODE principal|movimientos RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctplec51 JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP YYYY-MM MN|US PLAN_CODE principal|movimientos RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctple551 JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP YYYY-MM MN|US PLAN_CODE principal|movimientos RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctple553 BANK_ACCOUNTS JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP YYYY-MM MN|US PLAN_CODE principal|movimientos RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctple52 JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP YYYY-MM MN|US PLAN_CODE principal|movimientos RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctplec52 JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP YYYY-MM MN|US PLAN_CODE principal|movimientos RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctple552 JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP YYYY-MM MN|US PLAN_CODE principal|movimientos RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctple561 JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP MN|US PLAN_CODE principal|movimientos S|N RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctple562 BANK_ACCOUNTS JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP MN|US PLAN_CODE principal|movimientos S|N RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctplec61 JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP MN|US PLAN_CODE principal|movimientos S|N RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctple61 JOURNAL ACCOUNTS PERIODS STATES VOUCHER_MAP MN|US PLAN_CODE principal|movimientos S|N RUC OUTPUT_DIR"
        );
        eprintln!(
            "       contable ctcpl557 JOURNAL ACCOUNTS SUBJOURNALS PERIODS STATES|- MN|US principal|movimientos S|N S|N S|N S|N all|empty|none all|empty|none"
        );
        eprintln!("       contable ctdiar01 JOURNAL ACCOUNTS SUBJOURNALS START END [S|N]");
        eprintln!(
            "       contable ctcost09 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS YYYY-MM MN|US CENTER_START CENTER_END mensual|acumulado [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctarea05 JOURNAL.csv AREAS.csv YYYY MM MN|US --accounts ACCOUNTS.csv"
        );
        eprintln!(
            "       contable areas importar CTG.csv | contable areas grupos importar CTG.csv"
        );
        eprintln!(
            "       contable areas asignar-grupo AREAS.csv GROUPS.csv AREA_CODE GROUP_CODE|-"
        );
        eprintln!(
            "       contable areas listar AREAS.csv [QUERY] | contable areas agregar AREAS.csv CODE NAME"
        );
        eprintln!(
            "       contable areas modificar AREAS.csv CODE NAME | contable areas eliminar AREAS.csv JOURNAL.csv CODE"
        );
        eprintln!(
            "       contable ctarea01 JOURNAL AREAS DATE_START DATE_END MN|US --accounts ACCOUNTS.csv"
        );
        eprintln!(
            "       contable ctarea02 JOURNAL ACCOUNTS AREAS STATES|- DATE_START DATE_END MN|US principal|movimientos|ambas"
        );
        eprintln!("       contable ctarea04 JOURNAL ACCOUNTS YYYY-MM-START YYYY-MM-END MN|US");
        eprintln!(
            "       contable ctarea04 resumen JOURNAL ACCOUNTS AREAS DATE_START DATE_END AREA_START AREA_END MN|US"
        );
        eprintln!(
            "       contable ctarea06 STATES JOURNAL ACCOUNTS AREAS ANNEXES DATE_START DATE_END MN|US AREA_START AREA_END area-cuenta-anexo|area-cuenta|area-anexo principal|movimientos|ambas"
        );
        eprintln!(
            "       contable ctarea07 STATES JOURNAL ACCOUNTS AREAS ANNEXES DOCUMENT_TYPES DATE_START DATE_END MN|US AREA_START AREA_END area-cuenta-anexo|area-cuenta|area-anexo principal|movimientos|ambas [COST_CENTERS|-] [--annex-type TYPE] [--account-range START END] [--exercise YYYY]"
        );
        eprintln!(
            "       contable ctarea08 JOURNAL ACCOUNTS AREAS DATE_START DATE_END AREA_START AREA_END MN|US"
        );
        eprintln!(
            "       contable ctarea03 JOURNAL ACCOUNTS AREAS YYYY-MM MN|US [--groups AREA_GROUPS]"
        );
        eprintln!("       {TIPOS_DOCUMENTO_USAGE}");
        eprintln!("       {CTDOCF01_USAGE}");
        eprintln!("       {TIPO_CAMBIO_USAGE}");
        eprintln!("       {CTCAMB01_USAGE}");
        eprintln!("       {CTCAMB02_USAGE}");
        eprintln!("       {CTCAMB03_USAGE}");
        eprintln!("       {CTCHEQ07_USAGE}");
        eprintln!("       {CTTABE01_USAGE}");
        eprintln!("       {TABLAS_GENERALES_CABECERAS_USAGE}");
        eprintln!("       {TABLAS_GENERALES_USAGE}");
        eprintln!("       {PARAMETROS_GENERALES_USAGE}");
        eprintln!("       {CTPARA01_USAGE}");
        eprintln!("       {CTMOVI621_USAGE}");
        eprintln!("       {DOCUMENTOS_ANTIGUEDAD_USAGE}");
        eprintln!("       {DOCUMENTOS_VENCIMIENTO_USAGE}");
        eprintln!("       {CTVENC02_USAGE}");
        eprintln!("       {CTDOCU02_USAGE}");
        eprintln!("       {CTDOCU03_USAGE}");
        eprintln!("       {CTDOCU04_USAGE}");
        eprintln!("       {CTDOCU09_USAGE}");
        eprintln!("       {CTDOCU10_USAGE}");
        eprintln!("       {CTDOCU19_USAGE}");
        eprintln!("       {CTDOCU01_USAGE}");
        eprintln!("       {CTDOCU16_USAGE}");
        eprintln!("       {CTCUEN01_USAGE}");
        eprintln!("       {CTCUEN02_USAGE}");
        eprintln!("       {CTCUEN04_USAGE}");
        eprintln!(
            "       contable ctcost30 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS YYYY-MM MN|US CENTER_START CENTER_END rubro|cuenta S|N [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {}", contabilidad::ctcost13::USAGE);
        eprintln!("       {}", contabilidad::ctcost14::USAGE);
        eprintln!(
            "       contable ctcost31 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS YYYY-MM MN|US CENTER_START CENTER_END S|N [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!("       {}", ctcost::CTCOST28_USAGE);
        eprintln!(
            "       contable ctcost32 PERIODS STATES JOURNAL ACCOUNTS RATES COST_CENTERS YYYY-MM CENTER_START CENTER_END ACCOUNT_START ACCOUNT_END principal|movimientos|ambas S|N [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctcost33 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS YYYY-MM MN|US [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctcost34 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS YYYY-MM MN|US CENTER_START CENTER_END LEVEL_1_TO_5 [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctcost35 PERIODS STATES JOURNAL ACCOUNTS RATES FORMATS COST_CENTERS YYYY-MM MN|US CENTER_START CENTER_END [--references ANNEXES DOCUMENT_TYPES]"
        );
        eprintln!(
            "       contable ctcost41 JOURNAL ACCOUNTS COST_CENTERS AREAS STATES|- DATE_START DATE_END CENTER_START CENTER_END AREA_START AREA_END S|N principal|movimientos|ambas"
        );
        eprintln!(
            "       contable ctcost42 JOURNAL ACCOUNTS COST_CENTERS AREAS DATE_START DATE_END CENTER_START CENTER_END AREA_START AREA_END S|N S|N SPACING_0_TO_9"
        );
        eprintln!(
            "       contable ctcost43 JOURNAL ACCOUNTS COST_CENTERS STATES|- DATE_START DATE_END CENTER_START CENTER_END ACCOUNT_START ACCOUNT_END S|N principal|movimientos|ambas"
        );
        eprintln!(
            "       contable ctcost44 JOURNAL ACCOUNTS COST_CENTERS YYYY-MM CENTER ANNEX_START|-"
        );
        eprintln!(
            "       contable ctpvc01 JOURNAL ACCOUNTS FORMATS COST_CENTERS ANNEXES ANNEX_TYPE ACCOUNT_START ACCOUNT_END ANNEX_START ANNEX_END CENTER_START CENTER_END DATE_START DATE_END S|N S|N cuenta-anexo-centro|centro-cuenta-anexo"
        );
        eprintln!(
            "       contable cuentas-origen-destino ACCOUNTS MN|US ACCOUNT_START ACCOUNT_END"
        );
        eprintln!("       {CTCOST12_USAGE}");
        eprintln!("       contable plan-cuentas automaticas ACCOUNTS ACCOUNT_START ACCOUNT_END");
        eprintln!(
            "       contable plan-cuentas por-formato ACCOUNTS FORMATS TABLE resumidos|completos"
        );
        eprintln!(
            "       contable ctplan01 agregar|modificar|eliminar|consultar|buscar|configurar|configurar-control|configurar-externa|configurar-estado|formatos ..."
        );
        eprintln!(
            "       contable ctplan01 configurar-externa ACCOUNTS.csv EXTERNAL_ACCOUNTS.csv ACCOUNT EXTERNAL_ACCOUNT"
        );
        eprintln!("       contable ctpbis01 listar|asignar|masivo ...");
        eprintln!("       contable ctplan05 ACCOUNTS [QUERY]");
        eprintln!("       contable ctplan02 ACCOUNTS ACCOUNT_START ACCOUNT_END");
        eprintln!("       {CTPLAN06_USAGE}");
        eprintln!("       contable ctplan07 ACCOUNTS FORMATS TABLE resumidos|completos");
        eprintln!(
            "       contable ctplex01 crear|importar|listar|consultar|agregar|modificar|eliminar ..."
        );
        eprintln!(
            "       contable ctplex03 listar|agrupar EXTERNAL_ACCOUNTS.csv [COMPANY_ACCOUNTS.csv] START END"
        );
        eprintln!("       {PLAN_CUENTAS_SUNAT_USAGE}");
        eprintln!("       {}", contabilidad::ctplab01::USAGE);
        eprintln!("       {SUNAT_CPE_USAGE}");
        eprintln!("       {CTPRXM_USAGE}");
        eprintln!("       {}", ctmovi61::USAGE);
        eprintln!("       {}", ctmovi62::USAGE);
        eprintln!("       {PLAN_CUENTAS_SUNAT_ASSIGNMENTS_USAGE}");
        eprintln!("       {PLAN_CUENTAS_SUNAT_ASSIGN_USAGE}");
        eprintln!("       {PLAN_CUENTAS_SUNAT_LIST_ASSIGNMENTS_USAGE}");
        eprintln!("       {PLAN_CUENTAS_SUNAT_DELETE_ASSIGNMENT_USAGE}");
        eprintln!(
            "       contable ctbals03 inicializar | asignar COMPANY_ACCOUNTS SUNAT_ACCOUNTS ASSIGNMENTS COMPANY_CODE SUNAT_CODE | listar COMPANY_ACCOUNTS SUNAT_ACCOUNTS ASSIGNMENTS | eliminar ASSIGNMENTS COMPANY_CODE"
        );
        eprintln!(
            "       {}",
            contabilidad::ctbals01::USAGE.trim_start_matches("usage: ")
        );
        eprintln!("       {PLAN_CUENTAS_SUNAT_PENDING_USAGE}");
        eprintln!("       {PLAN_CUENTAS_SUNAT_PREVIEW_USAGE}");
        eprintln!(
            "       contable elementos-costo JOURNAL ACCOUNTS COST_CENTERS MN|US ACCOUNT_START ACCOUNT_END S|N"
        );
        eprintln!(
            "       contable ctlibr101 crear|listar|consultar|agregar|modificar|eliminar ..."
        );
        eprintln!("       contable ctlibr1013 RUBRICS JOURNAL ACCOUNTS YYYY-MM MN|US");
        eprintln!("       contable ctlibr102 RUBRICS JOURNAL ACCOUNTS YYYY MN|US");
        eprintln!(
            "       contable ctlibr103 plantilla-rubros | RUBRICS JOURNAL ACCOUNTS WIP.csv YYYY MN|US"
        );
        eprintln!("       {}", consolidacion::USAGE);
        eprintln!(
            "       contable ctcons01 previo|definitivo PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM [COST_CENTERS|-] [ANNEXES|-] [DOCUMENT_TYPES|-] | ejecutar previo|definitivo PERIODS STATES JOURNAL ACCOUNTS RATES YYYY-MM OUTPUT_DIR [COST_CENTERS|-] [ANNEXES|-] [DOCUMENT_TYPES|-] [--transfers TRANSFERS.csv] [--general-tables GENERAL_TABLES.csv]"
        );
        eprintln!("       contable ctcons02 reabrir PERIODS YYYY-MM");
        eprintln!("       {CTTRAN01_USAGE}");
        return 2;
    };
    if let Err(error) = result {
        if error
            .downcast_ref::<io::Error>()
            .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe)
        {
            return 0;
        }
        if error.downcast_ref::<UsageError>().is_some() {
            eprintln!("{error}");
            return 2;
        }
        eprintln!("contable: {error}");
        return 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_descriptor_and_rejects_bad_record_length() {
        let mut dbf = vec![0; 65];
        dbf[8..10].copy_from_slice(&65u16.to_le_bytes());
        dbf[10..12].copy_from_slice(&11u16.to_le_bytes());
        dbf[32..36].copy_from_slice(b"CODE");
        dbf[43] = b'C';
        dbf[48] = 10;
        dbf[64] = 13;
        assert_eq!(
            raw::fields(&dbf).unwrap(),
            vec![("CODE".into(), 'C', 10, 0)]
        );
        dbf[10] = 12;
        assert!(raw::fields(&dbf).is_err());
    }
    #[test]
    fn quotes_csv() {
        assert_eq!(csv("a,\"b"), "\"a,\"\"b\"");
    }
}
