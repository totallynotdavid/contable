use std::{
    error::Error,
    ffi::OsString,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

pub const USAGE: &str = concat!(
    "contable ctmovi37 transferir-csv mes STATES JOURNAL YYYY-MM JOURNAL_OUT STATES_OUT | ",
    "contable ctmovi37 transferir-csv subdiario STATES JOURNAL YYYY SUBJOURNAL ",
    "VOUCHER_START VOUCHER_END JOURNAL_OUT STATES_OUT | ",
    "contable ctmovi37 transferir-a mes SOURCE_STATES SOURCE_JOURNAL YYYY-MM ",
    "TARGET_PERIODS TARGET_STATES TARGET_JOURNAL ACCOUNTS SUBJOURNALS ",
    "JOURNAL_OUT STATES_OUT COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|- | ",
    "contable ctmovi37 transferir-a subdiario SOURCE_STATES SOURCE_JOURNAL YYYY ",
    "SUBJOURNAL VOUCHER_START VOUCHER_END TARGET_PERIODS TARGET_STATES ",
    "TARGET_JOURNAL ACCOUNTS SUBJOURNALS JOURNAL_OUT STATES_OUT ",
    "COST_CENTERS|- ANNEXES|- DOCUMENT_TYPES|- AREAS|-"
);

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn route(args: &mut [OsString]) -> bool {
    if args.get(1).is_none_or(|command| command != "ctmovi37") {
        return false;
    }

    match args.get(2).map(|operation| operation.to_string_lossy()) {
        Some(operation) if operation == "transferir-csv" => {
            args[1] = OsString::from("comprobantes");
            true
        }
        Some(operation) if operation == "transferir-a" => {
            args[1] = OsString::from("ctmovi37-direct");
            true
        }
        _ => false,
    }
}

pub fn transferir_a(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    match args.get(3).and_then(|value| value.to_str()) {
        Some("mes") if args.len() == 18 => transferir_y_cargar(
            TransferSelection::Mes(args[6].to_str().ok_or("month must be UTF-8")?),
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[7]),
            Path::new(&args[8]),
            Path::new(&args[9]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            Path::new(&args[13]),
            optional_path(args, 14),
            optional_path(args, 15),
            optional_path(args, 16),
            optional_path(args, 17),
            io::stdout().lock(),
        ),
        Some("subdiario") if args.len() == 21 => transferir_y_cargar(
            TransferSelection::Subdiario {
                year: args[6].to_str().ok_or("year must be UTF-8")?,
                subjournal: args[7].to_str().ok_or("subjournal must be UTF-8")?,
                voucher_start: args[8].to_str().ok_or("voucher start must be UTF-8")?,
                voucher_end: args[9].to_str().ok_or("voucher end must be UTF-8")?,
            },
            Path::new(&args[4]),
            Path::new(&args[5]),
            Path::new(&args[10]),
            Path::new(&args[11]),
            Path::new(&args[12]),
            Path::new(&args[13]),
            Path::new(&args[14]),
            Path::new(&args[15]),
            Path::new(&args[16]),
            optional_path(args, 17),
            optional_path(args, 18),
            optional_path(args, 19),
            optional_path(args, 20),
            io::stdout().lock(),
        ),
        _ => Err(USAGE.into()),
    }
}

enum TransferSelection<'a> {
    Mes(&'a str),
    Subdiario {
        year: &'a str,
        subjournal: &'a str,
        voucher_start: &'a str,
        voucher_end: &'a str,
    },
}

fn transferir_y_cargar(
    selection: TransferSelection<'_>,
    source_states: &Path,
    source_journal: &Path,
    target_periods: &Path,
    target_states: &Path,
    target_journal: &Path,
    accounts: &Path,
    subjournals: &Path,
    journal_output: &Path,
    states_output: &Path,
    cost_centers: Option<&Path>,
    annexes: Option<&Path>,
    document_types: Option<&Path>,
    areas: Option<&Path>,
    out: impl Write,
) -> Result<(), Box<dyn Error>> {
    let temporary = TemporaryTransfer::create()?;
    let transfer_journal = temporary.0.join("journal.csv");
    let transfer_states = temporary.0.join("states.csv");
    let sink = io::sink();
    match selection {
        TransferSelection::Mes(month) => {
            super::comprobantes::transferencia_csv::por_mes(
                source_states,
                source_journal,
                month,
                &transfer_journal,
                &transfer_states,
                sink,
            )?;
        }
        TransferSelection::Subdiario {
            year,
            subjournal,
            voucher_start,
            voucher_end,
        } => {
            super::comprobantes::transferencia_csv::por_subdiario(
                source_states,
                source_journal,
                year,
                subjournal,
                voucher_start,
                voucher_end,
                &transfer_journal,
                &transfer_states,
                sink,
            )?;
        }
    }
    super::comprobantes::transferencia_csv::cargar(
        target_periods,
        target_states,
        target_journal,
        accounts,
        subjournals,
        &transfer_journal,
        &transfer_states,
        journal_output,
        states_output,
        cost_centers,
        annexes,
        document_types,
        areas,
        out,
    )
}

struct TemporaryTransfer(PathBuf);

impl TemporaryTransfer {
    fn create() -> Result<Self, Box<dyn Error>> {
        let parent = std::env::temp_dir();
        for _ in 0..128 {
            let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(
                "contable-ctmovi37-{}-{sequence}.tmp",
                std::process::id()
            ));
            match create_private_directory(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error.into()),
            }
        }
        Err("could not create a unique CTMOVI37 transfer directory".into())
    }
}

fn create_private_directory(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;

        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir(path)
    }
}

impl Drop for TemporaryTransfer {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn optional_path(args: &[OsString], index: usize) -> Option<&Path> {
    (args[index] != "-").then(|| Path::new(&args[index]))
}
