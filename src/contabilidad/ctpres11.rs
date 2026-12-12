use std::{error::Error, ffi::OsString, fs, io::Write, path::Path};

const USAGE: &str = "usage: contable ctpres11 inicializar | exportar BUDGET.csv | listar BUDGET.csv [YYYY-MM|-] [CENTER|XXXXXX|-] [ACCOUNT|-] | agregar|modificar BUDGET.csv ACCOUNTS.csv COST_CENTERS.csv YYYY-MM CENTER|XXXXXX ACCOUNT AMOUNT | eliminar BUDGET.csv YYYY-MM CENTER|XXXXXX ACCOUNT | importar BUDGET.csv INPUT.csv ACCOUNTS.csv COST_CENTERS.csv overwrite|new-only";

pub fn run(args: &[OsString], mut out: impl Write) -> Result<(), Box<dyn Error>> {
    let verb = args.first().ok_or(USAGE)?.to_str().ok_or(USAGE)?;
    let uses_budget = matches!(
        (verb, args.len()),
        ("exportar", 2)
            | ("listar", 2..=5)
            | ("agregar" | "modificar", 8)
            | ("eliminar", 5)
            | ("importar", 6)
    );
    if verb == "inicializar" {
        if args.len() != 1 {
            return Err(USAGE.into());
        }
    } else if uses_budget {
        validate_legacy_budget(&fs::read(Path::new(args.get(1).ok_or(USAGE)?))?)?;
    } else {
        return Err(USAGE.into());
    }
    let mut output = Vec::new();
    match (verb, args.len()) {
        ("inicializar", 1) => crate::contabilidad::ctpres30::inicializar(&mut output)?,
        ("exportar", 2) => {
            crate::contabilidad::ctpres30::exportar(Path::new(&args[1]), &mut output)?
        }
        ("listar", 2..=5) => {
            let period = value(args, 2);
            let center = value(args, 3);
            let account = value(args, 4);
            let (basis, cost_center) = match center.as_deref() {
                Some("XXXXXX") => (Some("income"), None),
                Some(value) => (Some("cost-center"), Some(value)),
                None => (None, None),
            };
            crate::contabilidad::ctpres30::listar(
                Path::new(&args[1]),
                period.as_deref(),
                basis,
                cost_center,
                account.as_deref(),
                &mut output,
            )?
        }
        ("agregar" | "modificar", 8) => {
            let period = args[4].to_str().ok_or(USAGE)?;
            let center = args[5].to_str().ok_or(USAGE)?;
            let account = args[6].to_str().ok_or(USAGE)?;
            let amount = args[7].to_str().ok_or(USAGE)?;
            let (basis, cost_center) = budget_basis(center);
            let key = crate::contabilidad::ctpres30::KeyInput {
                period,
                currency: "MN",
                basis,
                cost_center,
                statement: "-",
                account,
            };
            let path = Path::new(&args[1]);
            let accounts = Path::new(&args[2]);
            let centers = Path::new(&args[3]);
            if verb == "agregar" {
                crate::contabilidad::ctpres30::agregar(
                    path,
                    accounts,
                    centers,
                    key,
                    amount,
                    &mut output,
                )?
            } else {
                crate::contabilidad::ctpres30::modificar(
                    path,
                    accounts,
                    centers,
                    key,
                    amount,
                    &mut output,
                )?
            }
        }
        ("eliminar", 5) => {
            let period = args[2].to_str().ok_or(USAGE)?;
            let center = args[3].to_str().ok_or(USAGE)?;
            let account = args[4].to_str().ok_or(USAGE)?;
            let (basis, cost_center) = budget_basis(center);
            crate::contabilidad::ctpres30::eliminar(
                Path::new(&args[1]),
                crate::contabilidad::ctpres30::KeyInput {
                    period,
                    currency: "MN",
                    basis,
                    cost_center,
                    statement: "-",
                    account,
                },
                &mut output,
            )?
        }
        ("importar", 6) => crate::contabilidad::ctpres30::importar(
            Path::new(&args[1]),
            Path::new(&args[2]),
            Path::new(&args[3]),
            Path::new(&args[4]),
            args[5].to_str().ok_or(USAGE)?,
            &mut output,
        )?,
        _ => return Err(USAGE.into()),
    }
    validate_legacy_budget(&output)?;
    out.write_all(&output)?;
    Ok(())
}

fn validate_legacy_budget(data: &[u8]) -> Result<(), Box<dyn Error>> {
    crate::contabilidad::ctpres30::validar_moneda(data, "MN")?;
    if crate::contabilidad::ctpres30::read_report_rows(data)?
        .iter()
        .any(|row| !row.statement.is_empty())
    {
        return Err("CTPRES11 does not represent format-specific income budgets".into());
    }
    Ok(())
}

fn value(args: &[OsString], index: usize) -> Option<String> {
    args.get(index)
        .and_then(|value| value.to_str())
        .filter(|value| *value != "-")
        .map(str::to_owned)
}

fn budget_basis(center: &str) -> (&'static str, &str) {
    if center == "XXXXXX" {
        ("income", "-")
    } else {
        ("cost-center", center)
    }
}
