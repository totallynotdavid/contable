use super::{
    compras, declaracion, deuda, percepciones, rentas, retenciones, validate_period, ventas,
};
use std::{
    error::Error,
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

pub fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if !matches!(args.len(), 21 | 23) {
        return Err(super::USAGE.into());
    }

    let text = |index: usize| args[index].to_string_lossy().into_owned();
    let period = text(4);
    let regime = text(5);
    let company = text(6);
    let tables_path = Path::new(&args[7]);
    let accounts_path = Path::new(&args[8]);
    let sales_path = Path::new(&args[9]);
    let references_path = Path::new(&args[10]);
    let purchases_path = Path::new(&args[11]);
    let headers_path = Path::new(&args[12]);
    let details_path = Path::new(&args[13]);
    let journal_path = details_path;
    let annexes_path = Path::new(&args[14]);
    let factors_path = Path::new(&args[15]);
    let previous_path = Path::new(&args[16]);
    let current_formula_headers = Path::new(&args[17]);
    let current_formula_details = Path::new(&args[18]);
    let historical_sales_directory = Path::new(&args[19]);
    let output_dir = Path::new(&args[20]);

    validate_period(&period)?;
    if output_dir.exists() {
        return Err(format!("output directory already exists: {}", output_dir.display()).into());
    }

    let scratch = ScratchDir::new(output_dir)?;
    let (formula_header_path, formula_detail_path) = if args.len() == 23 {
        let draft_paths = [Path::new(&args[21]), Path::new(&args[22])];
        let merged = declaracion::merge_formulas(
            &period,
            None,
            &[
                current_formula_headers,
                current_formula_details,
                draft_paths[0],
                draft_paths[1],
            ],
        )?;
        let header_path = scratch.path.join("CTLQFC-merged.csv");
        let detail_path = scratch.path.join("CTLQFD-merged.csv");
        fs::write(&header_path, &merged.0)?;
        fs::write(&detail_path, &merged.1)?;
        (header_path, detail_path)
    } else {
        (
            current_formula_headers.to_path_buf(),
            current_formula_details.to_path_buf(),
        )
    };

    let mut sales = Vec::new();
    ventas::calcular(
        &period,
        sales_path,
        references_path,
        tables_path,
        &formula_header_path,
        &formula_detail_path,
        journal_path,
        &mut sales,
    )?;
    let sales_workpaper_path = scratch.write("CTTRI01-sales.csv", &sales)?;

    let mut purchases = Vec::new();
    compras::liquidar(
        &period,
        purchases_path,
        tables_path,
        &formula_header_path,
        &formula_detail_path,
        journal_path,
        &sales_workpaper_path,
        historical_sales_directory,
        &mut purchases,
    )?;
    let purchases_workpaper_path = scratch.write("CTTRI01-purchases.csv", &purchases)?;

    let mut perception = Vec::new();
    percepciones::calcular(
        &period,
        tables_path,
        accounts_path,
        journal_path,
        annexes_path,
        &mut perception,
    )?;
    let perception_workpaper_path = scratch.write("CTTRI01-perception-casilla.csv", &perception)?;

    let mut retention = Vec::new();
    retenciones::calcular(
        &period,
        tables_path,
        accounts_path,
        headers_path,
        details_path,
        annexes_path,
        &mut retention,
    )?;
    let retention_workpaper_path = scratch.write("CTTRI01-retention-casilla.csv", &retention)?;

    let mut rental = Vec::new();
    rentas::calcular(
        &period,
        &regime,
        &company,
        tables_path,
        &sales_workpaper_path,
        factors_path,
        &mut rental,
    )?;
    let rental_workpaper_path = scratch.write("CTTRI01-renta.csv", &rental)?;

    let mut debt = Vec::new();
    deuda::calcular(
        &period,
        previous_path,
        &formula_header_path,
        &formula_detail_path,
        journal_path,
        &[
            &sales_workpaper_path,
            &purchases_workpaper_path,
            &perception_workpaper_path,
            &retention_workpaper_path,
            &rental_workpaper_path,
        ],
        &mut debt,
    )?;

    let tables = vec![
        ("CTTRI01-sales.csv", sales),
        ("CTTRI01-purchases.csv", purchases),
        ("CTTRI01-perception-casilla.csv", perception),
        ("CTTRI01-retention-casilla.csv", retention),
        ("CTTRI01-renta.csv", rental),
        ("CTTRI01-deuda.csv", debt),
    ];
    let output_tables = tables
        .iter()
        .map(|(name, contents)| (*name, contents.as_slice()))
        .collect::<Vec<_>>();
    declaracion::publish_tables(output_dir, &output_tables)?;
    Ok(())
}

struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    fn new(output_dir: &Path) -> Result<Self, Box<dyn Error>> {
        let parent = output_dir
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let name = output_dir
            .file_name()
            .ok_or("output directory must have a final path component")?
            .to_string_lossy();
        let path = parent.join(format!(".{name}.recalc-{}", std::process::id()));
        if path.exists() {
            return Err(format!(
                "temporary calculation directory already exists: {}",
                path.display()
            )
            .into());
        }
        fs::create_dir(&path)?;
        Ok(Self { path })
    }

    fn write(&self, name: &str, contents: &[u8]) -> Result<PathBuf, Box<dyn Error>> {
        let path = self.path.join(name);
        fs::write(&path, contents)?;
        Ok(path)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
