use crate::contabilidad;
use std::{
    io,
    path::{Path, PathBuf},
};

use super::optional_path;

struct PurchaseOptions {
    rates: Option<PathBuf>,
    general_tables: Option<PathBuf>,
    system_settings: Option<PathBuf>,
}

fn purchase_options(
    args: &[std::ffi::OsString],
    start: usize,
) -> Result<PurchaseOptions, Box<dyn std::error::Error>> {
    let mut positional = Vec::new();
    let mut system_settings = None;
    let mut index = start;
    while index < args.len() {
        if args[index] == "--system-settings" {
            if system_settings.is_some() {
                return Err("--system-settings may be supplied only once".into());
            }
            let path = args
                .get(index + 1)
                .filter(|path| !path.to_string_lossy().starts_with("--"))
                .ok_or("--system-settings requires a raw CTG.csv path")?;
            system_settings = Some(PathBuf::from(path));
            index += 2;
        } else {
            if args[index].to_string_lossy().starts_with("--") {
                return Err(
                    format!("unknown purchase option {}", args[index].to_string_lossy()).into(),
                );
            }
            positional.push(PathBuf::from(&args[index]));
            if positional.len() > 2 {
                return Err("purchase commands accept at most rates and general-table CSVs".into());
            }
            index += 1;
        }
    }
    let optional_path = |index: usize| {
        positional
            .get(index)
            .filter(|path| path.as_path() != Path::new("-"))
            .cloned()
    };
    Ok(PurchaseOptions {
        rates: optional_path(0),
        general_tables: optional_path(1),
        system_settings,
    })
}

pub(super) fn ejecutar_ctmovi09(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctmovi09;
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "preparar-journal" => {
            ctmovi09::preparar_journal(Path::new(&args[3]), io::stdout().lock())
        }
        (Some(command), 14) if command == "crear-cartera" => ctmovi09::crear_registro_cartera(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[6]),
            &args[7].to_string_lossy(),
            &args[8].to_string_lossy(),
            &args[9].to_string_lossy(),
            &args[10].to_string_lossy(),
            &args[11].to_string_lossy(),
            &args[12].to_string_lossy(),
            Path::new(&args[13]),
            io::stdout().lock(),
        ),
        (Some(command), count) if command == "generar-provision" && (16..=20).contains(&count) => {
            let options = purchase_options(args, 16)?;
            ctmovi09::generar_con_conversion(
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
                options.rates.as_deref(),
                options.general_tables.as_deref(),
                options.system_settings.as_deref(),
                io::stdout().lock(),
            )
        }
        _ => Err(CTMOVI09_USAGE.into()),
    }
}

pub(super) const CTMOVI09_USAGE: &str = "contable ctmovi09 preparar-journal JOURNAL.csv | crear-cartera CTCOMC.csv CTCOMD.csv CTTABL.csv CPCARX.csv SUBJOURNAL VOUCHER SUNAT_TYPE SOURCE_DOCUMENT_NUMBER USER CREATED_AT CPCARX_OUT.csv | generar-provision PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv HEADER.csv DETAILS.csv [RATES.csv|-] [GENERAL_TABLES.csv|-] [--system-settings RAW_CTG.csv]";

pub(super) fn ejecutar_ctmovi07(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctmovi07;
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "preparar-journal" => {
            ctmovi07::preparar_journal(Path::new(&args[3]), io::stdout().lock())
        }
        (Some(command), count) if command == "generar" && (21..=25).contains(&count) => {
            let options = purchase_options(args, 21)?;
            ctmovi07::generar(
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
                Path::new(&args[16]),
                Path::new(&args[17]),
                Path::new(&args[18]),
                &args[19].to_string_lossy(),
                &args[20].to_string_lossy(),
                options.rates.as_deref(),
                options.general_tables.as_deref(),
                options.system_settings.as_deref(),
                io::stdout().lock(),
            )
        }
        _ => Err(CTMOVI07_USAGE.into()),
    }
}

pub(super) const CTMOVI07_USAGE: &str = "contable ctmovi07 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv PURCHASE_HEADER.csv ORDERS.csv WAREHOUSE_RECEIPTS.csv ORDER_LINES.csv SELECTED_RECEIPTS.csv COMPANY ORDER_NUMBER [RATES.csv|-] [GENERAL_TABLES.csv|-] [--system-settings RAW_CTG.csv]";

pub(super) fn ejecutar_ctmovi31(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctmovi31;
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "preparar-journal" => {
            ctmovi31::preparar_journal(Path::new(&args[3]), io::stdout().lock())
        }
        (Some(command), count) if command == "generar" && (22..=26).contains(&count) => {
            let options = purchase_options(args, 22)?;
            ctmovi31::generar(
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
                Path::new(&args[16]),
                Path::new(&args[17]),
                Path::new(&args[18]),
                Path::new(&args[19]),
                &args[20].to_string_lossy(),
                &args[21].to_string_lossy(),
                options.rates.as_deref(),
                options.general_tables.as_deref(),
                options.system_settings.as_deref(),
                io::stdout().lock(),
            )
        }
        _ => Err(CTMOVI31_USAGE.into()),
    }
}

pub(super) const CTMOVI31_USAGE: &str = "contable ctmovi31 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv PURCHASE_HEADER.csv SISPAG_SUPPLIERS.csv ORDERS.csv WAREHOUSE_RECEIPTS.csv ORDER_LINES.csv SELECTED_RECEIPTS.csv COMPANY ORDER_NUMBER [RATES.csv|-] [GENERAL_TABLES.csv|-] --system-settings RAW_CTG.csv";

pub(super) fn ejecutar_ctmovi36(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctmovi36;
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "preparar-journal" => {
            ctmovi36::preparar_journal(Path::new(&args[3]), io::stdout().lock())
        }
        (Some(command), count) if command == "generar" && (17..=21).contains(&count) => {
            let options = purchase_options(args, 17)?;
            ctmovi36::generar(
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
                Path::new(&args[16]),
                options.rates.as_deref(),
                options.general_tables.as_deref(),
                options.system_settings.as_deref(),
                io::stdout().lock(),
            )
        }
        _ => Err(CTMOVI36_USAGE.into()),
    }
}

pub(super) const CTMOVI36_USAGE: &str = "contable ctmovi36 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv PURCHASE_HEADER.csv PURCHASE_DETAILS.csv IMPORT.csv [RATES.csv|-] GENERAL_TABLES.csv [--system-settings RAW_CTG.csv]";

pub(super) fn ejecutar_ctmovi38(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    ejecutar_ctmovi38_con_fecha(args, false)
}

pub(super) fn ejecutar_ctmovi48(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    ejecutar_ctmovi38_con_fecha(args, true)
}

fn ejecutar_ctmovi38_con_fecha(
    args: &[std::ffi::OsString],
    document_date: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::{ctmovi38, ctmovi48};
    let usage = if document_date {
        CTMOVI48_USAGE
    } else {
        CTMOVI38_USAGE
    };
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "preparar-journal" => {
            let prepare = if document_date {
                ctmovi48::preparar_journal
            } else {
                ctmovi38::preparar_journal
            };
            prepare(Path::new(&args[3]), io::stdout().lock())
        }
        (Some(command), count) if command == "generar" && (19..=23).contains(&count) => {
            let options = purchase_options(args, 19)?;
            let generate = if document_date {
                ctmovi48::generar
            } else {
                ctmovi38::generar
            };
            generate(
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
                Path::new(&args[16]),
                options.rates.as_deref(),
                options.general_tables.as_deref(),
                options.system_settings.as_deref(),
                &args[17].to_string_lossy(),
                &args[18].to_string_lossy(),
                io::stdout().lock(),
            )
        }
        _ => Err(usage.into()),
    }
}

pub(super) const CTMOVI38_USAGE: &str = "contable ctmovi38 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv HEADER.csv WAREHOUSE_PARTS.csv SELECTED_PARTS.csv ENTRY_DATE_START ENTRY_DATE_END [RATES.csv|-] [GENERAL_TABLES.csv|-] [--system-settings RAW_CTG.csv]";
pub(super) const CTMOVI48_USAGE: &str = "contable ctmovi48 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv HEADER.csv WAREHOUSE_PARTS.csv SELECTED_PARTS.csv DOCUMENT_DATE_START DOCUMENT_DATE_END [RATES.csv|-] [GENERAL_TABLES.csv|-] [--system-settings RAW_CTG.csv]";

pub(super) fn ejecutar_ctmovf09(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctmovf09;
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "preparar-journal" => {
            ctmovf09::preparar_journal(Path::new(&args[3]), io::stdout().lock())
        }
        (Some(command), count) if command == "generar" && (16..=20).contains(&count) => {
            let options = purchase_options(args, 16)?;
            ctmovf09::generar(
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
                options.rates.as_deref(),
                options.general_tables.as_deref(),
                options.system_settings.as_deref(),
                io::stdout().lock(),
            )
        }
        _ => Err(CTMOVF09_USAGE.into()),
    }
}

pub(super) const CTMOVF09_USAGE: &str = "contable ctmovf09 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv HEADER.csv DETAILS.csv [RATES.csv|-] [GENERAL_TABLES.csv|-] [--system-settings RAW_CTG.csv]";

pub(super) fn ejecutar_ctmovi43_45(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctmovi43;
    let usage = match args.get(1).map(|command| command.to_string_lossy()) {
        Some(command) if command == "ctmovi45" => CTMOVI45_USAGE,
        Some(command) if command == "ctmovi70" => CTMOVI70_USAGE,
        _ => CTMOVI43_USAGE,
    };
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "preparar-journal" => {
            ctmovi43::preparar_journal(Path::new(&args[3]), io::stdout().lock())
        }
        (Some(command), count) if command == "generar" && (18..=25).contains(&count) => {
            let trailing = &args[18..];
            let mut optional_files = Vec::new();
            let mut cash_subjournals_file = None;
            let mut cash_accounts_file = None;
            let mut seen_named_option = false;
            let mut index = 0;
            while index < trailing.len() {
                match trailing[index].as_os_str() {
                    value if value == std::ffi::OsStr::new("--cash-subjournals") => {
                        if cash_subjournals_file.is_some() || index + 1 == trailing.len() {
                            return Err(usage.into());
                        }
                        cash_subjournals_file = Some(&trailing[index + 1]);
                        seen_named_option = true;
                        index += 2;
                    }
                    value if value == std::ffi::OsStr::new("--cash-accounts") => {
                        if cash_accounts_file.is_some() || index + 1 == trailing.len() {
                            return Err(usage.into());
                        }
                        cash_accounts_file = Some(&trailing[index + 1]);
                        seen_named_option = true;
                        index += 2;
                    }
                    value if value.to_string_lossy().starts_with("--") => {
                        return Err(usage.into());
                    }
                    value => {
                        if seen_named_option || optional_files.len() == 3 {
                            return Err(usage.into());
                        }
                        optional_files.push(value.to_os_string());
                        index += 1;
                    }
                }
            }
            if optional_files.len() > 3 {
                return Err(usage.into());
            }
            let optional_path = |index: usize| {
                optional_files
                    .get(index)
                    .filter(|value| value.as_os_str() != std::ffi::OsStr::new("-"))
                    .map(Path::new)
            };
            let rates_path = optional_path(0);
            let general_tables_path = optional_path(1);
            let other_tax_accounts_path = optional_path(2);
            let cash_subjournals_path = cash_subjournals_file
                .filter(|value| value.as_os_str() != std::ffi::OsStr::new("-"))
                .map(Path::new);
            let cash_accounts_path = cash_accounts_file
                .filter(|value| value.as_os_str() != std::ffi::OsStr::new("-"))
                .map(Path::new);
            ctmovi43::generar(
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
                Path::new(&args[16]),
                Path::new(&args[17]),
                rates_path,
                general_tables_path,
                other_tax_accounts_path,
                cash_subjournals_path,
                cash_accounts_path,
                io::stdout().lock(),
            )
        }
        _ => Err(usage.into()),
    }
}

pub(super) const CTMOVI43_USAGE: &str = "contable ctmovi43 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS UNAFFECTED_ACCOUNTS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv HEADER.csv PURCHASES.csv DETAILS.csv [RATES.csv|-] [GENERAL_TABLES.csv|-] [OTHER_TAX_ACCOUNTS.csv|-] [--cash-subjournals CASH_PURCHASE_SUBJOURNALS.csv] [--cash-accounts CASH_PURCHASE_ACCOUNTS.csv]";
pub(super) const CTMOVI45_USAGE: &str = "contable ctmovi45 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS UNAFFECTED_ACCOUNTS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv HEADER.csv PURCHASES.csv DETAILS.csv [RATES.csv|-] [GENERAL_TABLES.csv|-] [OTHER_TAX_ACCOUNTS.csv|-] [--cash-subjournals CASH_PURCHASE_SUBJOURNALS.csv] [--cash-accounts CASH_PURCHASE_ACCOUNTS.csv]";
pub(super) const CTMOVI70_USAGE: &str = "contable ctmovi70 preparar-journal JOURNAL.csv | generar PURCHASE_ACCOUNTS PURCHASE_DOCUMENTS PURCHASE_SUBJOURNALS UNAFFECTED_ACCOUNTS PURCHASE_SETTINGS ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNALS COST_CENTERS AREAS JOURNAL.csv HEADER.csv PURCHASES.csv DETAILS.csv [RATES.csv|-] [GENERAL_TABLES.csv|-] [OTHER_TAX_ACCOUNTS.csv|-] [--cash-subjournals CASH_PURCHASE_SUBJOURNALS.csv] [--cash-accounts CASH_PURCHASE_ACCOUNTS.csv]";

pub(super) fn ejecutar_ctmovi12(
    args: &[std::ffi::OsString],
) -> Result<(), Box<dyn std::error::Error>> {
    use contabilidad::ctmovi12;
    match (args.get(2).map(|value| value.to_string_lossy()), args.len()) {
        (Some(command), 4) if command == "preparar-journal" => {
            ctmovi12::preparar_journal(Path::new(&args[3]), io::stdout().lock())
        }
        (Some(command), count) if command == "generar" && matches!(count, 19 | 20 | 21) => {
            let general_tables_path = optional_path(args, 19);
            if count == 21 {
                ctmovi12::generar_con_conversion(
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
                    Path::new(&args[16]),
                    Path::new(&args[17]),
                    Path::new(&args[18]),
                    optional_path(args, 20),
                    general_tables_path,
                    io::stdout().lock(),
                )
            } else {
                ctmovi12::generar(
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
                    Path::new(&args[16]),
                    Path::new(&args[17]),
                    Path::new(&args[18]),
                    general_tables_path,
                    io::stdout().lock(),
                )
            }
        }
        _ => Err(CTMOVI12_USAGE.into()),
    }
}

pub(super) const CTMOVI12_USAGE: &str = "contable ctmovi12 preparar-journal JOURNAL.csv | generar RECEIVABLE_ACCOUNTS SALES_DOCUMENTS SALES_SUBJOURNALS SETTINGS SALES_ACCOUNTS IGV_RATES ISC_RATES ACCOUNTS ANNEXES DOCUMENT_TYPES SUBJOURNAL_TABLE COST_CENTERS AREAS JOURNAL.csv HEADER.csv DETAILS.csv [GENERAL_TABLES.csv|-] [RATES.csv|-]";
