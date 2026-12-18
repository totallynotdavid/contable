use crate::contabilidad::{
    self,
    comprobantes::carga_csv::{Outputs, Sources},
};
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) const USAGE: &str = "contable ctmovi62 plantilla | validar SALES.csv | preparar SALES.csv GENERAL_TABLES.csv ACCOUNTS.csv [--voided-sales-out CSV] | registrar SALES.csv PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS RATES|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES JOURNAL_OUT STATES_OUT [--ctdocf CTDOCF.csv|- CTDOCF_OUT.csv] [--general-tables-out TABLES_OUT.csv] [--general-tables-audit-out AUDIT_OUT.csv] [--voided-sales-out CSV]";

pub(super) fn matches(args: &[OsString]) -> bool {
    args.get(1).is_some_and(|command| command == "ctmovi62")
}

pub(super) fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() == 3 && args[2] == "plantilla" {
        contabilidad::ctmovi62::plantilla(io::stdout().lock())
    } else if args.len() == 4 && args[2] == "validar" {
        contabilidad::ctmovi62::validar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() >= 3
        && args[2] == "preparar"
        && (args.len() == 6 || (args.len() == 8 && args[6] == "--voided-sales-out"))
    {
        contabilidad::ctmovi62::preparar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            (args.len() == 8).then(|| Path::new(&args[7])),
            io::stdout().lock(),
        )
    } else if args.len() >= 17 && args[2] == "registrar" {
        let (
            document_references,
            general_tables_output,
            general_tables_audit_output,
            voided_sales_output,
        ) = registration_options(args)?;
        let sources = Sources {
            periods: Path::new(&args[4]),
            states: Path::new(&args[5]),
            journal: Path::new(&args[6]),
            input: Path::new(&args[3]),
            accounts: Path::new(&args[7]),
            subjournals: Path::new(&args[8]),
            numbering: None,
            rates: super::optional_path(args, 9),
            cost_centers: super::optional_path(args, 10),
            annexes: super::optional_path(args, 11),
            document_types: super::optional_path(args, 12),
            areas: super::optional_path(args, 13),
            general_tables: Path::new(&args[14]),
            bank_accounts: None,
            bank_subjournals: None,
        };
        let outputs = Outputs {
            journal: Path::new(&args[15]),
            states: Path::new(&args[16]),
            numbering: None,
        };
        contabilidad::ctmovi62::registrar(
            sources,
            outputs,
            document_references,
            general_tables_output,
            general_tables_audit_output,
            voided_sales_output,
            io::stdout().lock(),
        )
    } else {
        Err(USAGE.into())
    }
}

fn registration_options(
    args: &[OsString],
) -> Result<
    (
        Option<(&Path, &Path)>,
        Option<&Path>,
        Option<&Path>,
        Option<&Path>,
    ),
    Box<dyn Error>,
> {
    let mut document_references = None;
    let mut general_tables_output = None;
    let mut general_tables_audit_output = None;
    let mut voided_sales_output = None;
    let mut index = 17;
    while index < args.len() {
        match args[index].to_str() {
            Some("--ctdocf") if index + 2 < args.len() && document_references.is_none() => {
                document_references =
                    Some((Path::new(&args[index + 1]), Path::new(&args[index + 2])));
                index += 3;
            }
            Some("--general-tables-out")
                if index + 1 < args.len() && general_tables_output.is_none() =>
            {
                general_tables_output = Some(Path::new(&args[index + 1]));
                index += 2;
            }
            Some("--general-tables-audit-out")
                if index + 1 < args.len() && general_tables_audit_output.is_none() =>
            {
                general_tables_audit_output = Some(Path::new(&args[index + 1]));
                index += 2;
            }
            Some("--voided-sales-out")
                if index + 1 < args.len() && voided_sales_output.is_none() =>
            {
                voided_sales_output = Some(Path::new(&args[index + 1]));
                index += 2;
            }
            _ => return Err(USAGE.into()),
        }
    }
    Ok((
        document_references,
        general_tables_output,
        general_tables_audit_output,
        voided_sales_output,
    ))
}
