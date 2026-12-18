use crate::contabilidad::{
    self,
    comprobantes::carga_csv::{Outputs, Sources},
};
use std::{error::Error, ffi::OsString, io, path::Path};

pub(super) const USAGE: &str = "contable ctmovi61 plantilla | validar PURCHASES.csv | preparar PURCHASES.csv GENERAL_TABLES.csv ACCOUNTS.csv | registrar PURCHASES.csv PERIODS STATES JOURNAL ACCOUNTS SUBJOURNALS RATES|- COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- GENERAL_TABLES JOURNAL_OUT STATES_OUT [--ctdocf CTDOCF.csv|- CTDOCF_OUT.csv] [--general-tables-out TABLES_OUT.csv] [--general-tables-audit-out AUDIT_OUT.csv]";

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
        let options = registration_options(args)?;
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
            options.document_references,
            options.general_tables_output,
            options.general_tables_audit_output,
            io::stdout().lock(),
        )
    } else {
        Err(USAGE.into())
    }
}

struct RegistrationOptions<'a> {
    document_references: Option<(&'a Path, &'a Path)>,
    general_tables_output: Option<&'a Path>,
    general_tables_audit_output: Option<&'a Path>,
}

fn registration_options(args: &[OsString]) -> Result<RegistrationOptions<'_>, Box<dyn Error>> {
    let mut options = RegistrationOptions {
        document_references: None,
        general_tables_output: None,
        general_tables_audit_output: None,
    };
    let mut index = 17;
    while index < args.len() {
        match args[index].to_str() {
            Some("--ctdocf") if options.document_references.is_none() => {
                let source = args.get(index + 1).ok_or(USAGE)?;
                let destination = args.get(index + 2).ok_or(USAGE)?;
                options.document_references = Some((Path::new(source), Path::new(destination)));
                index += 3;
            }
            Some("--general-tables-out") if options.general_tables_output.is_none() => {
                let destination = args.get(index + 1).ok_or(USAGE)?;
                options.general_tables_output = Some(Path::new(destination));
                index += 2;
            }
            Some("--general-tables-audit-out") if options.general_tables_audit_output.is_none() => {
                let destination = args.get(index + 1).ok_or(USAGE)?;
                options.general_tables_audit_output = Some(Path::new(destination));
                index += 2;
            }
            _ => return Err(USAGE.into()),
        }
    }
    Ok(options)
}
