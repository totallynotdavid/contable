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
fn sql_templates_are_available_through_the_ctmovi40_cli_route() {
    let header = run(&["ctmovi40", "plantilla", "cc"]);
    assert!(
        header.status.success(),
        "{}",
        String::from_utf8_lossy(&header.stderr)
    );
    let rows = csv_records(&header);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].iter().collect::<Vec<_>>(),
        [
            "CSUBDIA", "CCOMPRO", "CFECCOM", "CCODMON", "CSITUA", "CTIPCAM", "CGLOSA", "CTOTAL",
            "CTIPO", "CFLAG", "CFECCAM", "CORIG", "CFORM", "CTIPCOM", "CEXTOR",
        ]
    );

    let year_map = run(&["ctmovi40", "plantilla", "year-map", "2016"]);
    assert!(
        year_map.status.success(),
        "{}",
        String::from_utf8_lossy(&year_map.stderr)
    );
    assert_eq!(
        csv_records(&year_map),
        [
            csv::StringRecord::from(vec!["year_suffix", "year"]),
            csv::StringRecord::from(vec!["16", "2016"]),
        ]
    );
}
