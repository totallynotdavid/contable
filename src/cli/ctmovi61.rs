use crate::contabilidad::{
    self,
    comprobantes::carga_csv::{Outputs, Sources},
};
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) const USAGE: &str = "contable ctmovi61 plantilla | validar PURCHASES.csv | preparar PURCHASES.csv GENERAL_TABLES.csv ACCOUNTS.csv | registrar PURCHASES.csv PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS RATES|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES JOURNAL_OUT STATES_OUT [--ctdocf CTDOCF.csv|- CTDOCF_OUT.csv] [--general-tables-out TABLES_OUT.csv]";

pub(super) fn matches(args: &[OsString]) -> bool {
    args.get(1).is_some_and(|command| command == "ctmovi61")
}

pub(super) fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if args.len() == 3 && args[2] == "plantilla" {
        contabilidad::ctmovi61::plantilla(io::stdout().lock())
    } else if args.len() == 4 && args[2] == "validar" {
        contabilidad::ctmovi61::validar(Path::new(&args[3]), io::stdout().lock())
    } else if args.len() == 6 && args[2] == "preparar" {
        contabilidad::ctmovi61::preparar(
            Path::new(&args[3]),
            Path::new(&args[4]),
            Path::new(&args[5]),
            io::stdout().lock(),
        )
    } else if args.len() >= 17 && args[2] == "registrar" {
        let (document_references, general_tables_output) = registration_options(args)?;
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
        contabilidad::ctmovi61::registrar(
            sources,
            outputs,
            document_references,
            general_tables_output,
            io::stdout().lock(),
        )
    } else {
        Err(USAGE.into())
    }
}

fn registration_options(
    args: &[OsString],
) -> Result<(Option<(&Path, &Path)>, Option<&Path>), Box<dyn Error>> {
    match args.get(17..).unwrap_or_default() {
        [] => Ok((None, None)),
        [flag, source, destination] if flag == "--ctdocf" => {
            Ok((Some((Path::new(source), Path::new(destination))), None))
        }
        [flag, destination] if flag == "--general-tables-out" => {
            Ok((None, Some(Path::new(destination))))
        }
        [
            document_flag,
            source,
            destination,
            tables_flag,
            tables_output,
        ] if document_flag == "--ctdocf" && tables_flag == "--general-tables-out" => Ok((
            Some((Path::new(source), Path::new(destination))),
            Some(Path::new(tables_output)),
        )),
        _ => Err(USAGE.into()),
    }
}
