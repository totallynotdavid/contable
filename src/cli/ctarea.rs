use super::{contabilidad, optional_path};
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) fn dispatch(args: &[OsString]) -> Option<Result<(), Box<dyn Error>>> {
    let command = args.get(1)?.to_str()?;
    let result = match command {
        "ctarea01" if args.len() == 9 && args[7] == "--accounts" => emitir_ctarea01(args),
        "ctarea02" if args.len() == 10 => emitir_ctarea02(args),
        "ctarea04" if args.len() == 11 && args[2] == "resumen" => emitir_ctarea04_resumen(args),
        "ctarea04" if args.len() == 7 => emitir_ctarea04(args),
        "ctarea05" if args.len() == 9 && args[7] == "--accounts" => emitir_ctarea05(args),
        "ctarea06" if args.len() == 14 => emitir_ctarea06(args),
        "ctarea07" if args.len() >= 15 => emitir_ctarea07(args),
        "ctarea08" if args.len() == 10 => emitir_ctarea08(args),
        "ctarea03" if matches!(args.len(), 7 | 9) => emitir_ctarea03(args),
        _ => return None,
    };
    Some(result)
}

fn emitir_ctarea01(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctarea01::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[8]),
        contabilidad::ctarea01::Selection {
            date_start: &args[4].to_string_lossy(),
            date_end: &args[5].to_string_lossy(),
            currency: &args[6].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctarea02(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctarea02::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        optional_path(args, 5),
        contabilidad::ctarea02::Selection {
            date_start: &args[6].to_string_lossy(),
            date_end: &args[7].to_string_lossy(),
            currency: &args[8].to_string_lossy(),
            glosa: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctarea08(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctarea08::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        contabilidad::ctarea08::Selection {
            date_start: &args[5].to_string_lossy(),
            date_end: &args[6].to_string_lossy(),
            area_start: &args[7].to_string_lossy(),
            area_end: &args[8].to_string_lossy(),
            currency: &args[9].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctarea04(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctarea04::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        contabilidad::ctarea04::Selection {
            month_start: &args[4].to_string_lossy(),
            month_end: &args[5].to_string_lossy(),
            currency: &args[6].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctarea04_resumen(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctarea08::emitir(
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        contabilidad::ctarea08::Selection {
            date_start: &args[6].to_string_lossy(),
            date_end: &args[7].to_string_lossy(),
            area_start: &args[8].to_string_lossy(),
            area_end: &args[9].to_string_lossy(),
            currency: &args[10].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctarea06(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctarea06::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        contabilidad::ctarea06::Selection {
            date_start: &args[7].to_string_lossy(),
            date_end: &args[8].to_string_lossy(),
            currency: &args[9].to_string_lossy(),
            area_start: &args[10].to_string_lossy(),
            area_end: &args[11].to_string_lossy(),
            subtotal: &args[12].to_string_lossy(),
            glosa: &args[13].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctarea07(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let (cost_centers_index, annex_type, account_start, account_end, exercise) =
        ctarea07_options(args)?;
    contabilidad::ctarea07::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        Path::new(&args[5]),
        Path::new(&args[6]),
        Path::new(&args[7]),
        cost_centers_index.and_then(|index| optional_path(args, index)),
        contabilidad::ctarea07::Selection {
            date_start: &args[8].to_string_lossy(),
            date_end: &args[9].to_string_lossy(),
            currency: &args[10].to_string_lossy(),
            area_start: &args[11].to_string_lossy(),
            area_end: &args[12].to_string_lossy(),
            subtotal: &args[13].to_string_lossy(),
            glosa: &args[14].to_string_lossy(),
            annex_type: &annex_type,
            account_start: &account_start,
            account_end: &account_end,
            exercise: &exercise,
        },
        io::stdout().lock(),
    )
}

fn ctarea07_options(
    args: &[std::ffi::OsString],
) -> Result<(Option<usize>, String, String, String, String), Box<dyn std::error::Error>> {
    let mut index = 15;
    let mut cost_centers = None;
    if args
        .get(index)
        .is_some_and(|value| !value.to_string_lossy().starts_with("--"))
    {
        cost_centers = Some(index);
        index += 1;
    }

    let mut annex_type = "-".to_owned();
    let mut account_start = "-".to_owned();
    let mut account_end = "-".to_owned();
    let mut exercise = "-".to_owned();
    let mut saw_annex_type = false;
    let mut saw_account_range = false;
    let mut saw_cost_centers = false;
    let mut saw_exercise = false;
    while index < args.len() {
        let option = args[index].to_string_lossy().into_owned();
        match option.as_str() {
            "--annex-type" => {
                if saw_annex_type || index + 1 >= args.len() {
                    return Err("--annex-type needs one value and may be used once".into());
                }
                annex_type = args[index + 1].to_string_lossy().into_owned();
                index += 2;
                saw_annex_type = true;
            }
            "--account-range" => {
                if saw_account_range || index + 2 >= args.len() {
                    return Err("--account-range needs a start and end and may be used once".into());
                }
                account_start = args[index + 1].to_string_lossy().into_owned();
                account_end = args[index + 2].to_string_lossy().into_owned();
                index += 3;
                saw_account_range = true;
            }
            "--exercise" => {
                if saw_exercise || index + 1 >= args.len() {
                    return Err("--exercise needs one year and may be used once".into());
                }
                exercise = args[index + 1].to_string_lossy().into_owned();
                index += 2;
                saw_exercise = true;
            }
            "--cost-centers" => {
                if cost_centers.is_some() || saw_cost_centers || index + 1 >= args.len() {
                    return Err("--cost-centers needs one path and may be used once".into());
                }
                cost_centers = Some(index + 1);
                index += 2;
                saw_cost_centers = true;
            }
            _ => return Err(format!("unknown CTAREA07 option {option}").into()),
        }
    }
    Ok((
        cost_centers,
        annex_type,
        account_start,
        account_end,
        exercise,
    ))
}

fn emitir_ctarea03(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    let area_groups = match args.len() {
        7 => None,
        9 if args[7] == "--groups" => Some(Path::new(&args[8])),
        9 => return Err("CTAREA03 optional area group argument must use --groups".into()),
        _ => return Err("invalid CTAREA03 arguments".into()),
    };
    contabilidad::ctarea03::emitir(
        Path::new(&args[2]),
        Path::new(&args[3]),
        Path::new(&args[4]),
        area_groups,
        contabilidad::ctarea03::Selection {
            period: &args[5].to_string_lossy(),
            currency: &args[6].to_string_lossy(),
        },
        io::stdout().lock(),
    )
}

fn emitir_ctarea05(args: &[std::ffi::OsString]) -> Result<(), Box<dyn std::error::Error>> {
    contabilidad::ctarea05::emitir(
        Path::new(&args[2]),
        Path::new(&args[8]),
        Path::new(&args[3]),
        &args[4].to_string_lossy(),
        &args[5].to_string_lossy(),
        &args[6].to_string_lossy(),
        io::stdout().lock(),
    )
}
