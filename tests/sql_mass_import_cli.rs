use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_contable"))
        .args(args)
        .output()
        .expect("run Contable CLI")
}

fn csv_records(output: &Output) -> Vec<csv::StringRecord> {
    csv::ReaderBuilder::new()
        .has_headers(false)
        .from_reader(output.stdout.as_slice())
        .records()
        .collect::<Result<_, _>>()
        .expect("parse CSV output")
}

#[test]
fn ctmovi61_cli_emits_the_purchase_import_template() {
    let output = run(&["ctmovi61", "plantilla"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let rows = csv_records(&output);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].len(), 35);
    assert_eq!(rows[0].get(0), Some("SubDiario"));
    assert_eq!(rows[0].get(34), Some("Anexo Cuenta de costo o gasto"));
}

#[test]
fn ctmovi62_cli_emits_the_sales_import_template() {
    let output = run(&["ctmovi62", "plantilla"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let rows = csv_records(&output);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].len(), 31);
    assert_eq!(rows[0].get(0), Some("SubDiario"));
    assert_eq!(rows[0].get(30), Some("Anexo de Referencia"));
}
